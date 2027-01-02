use crate::{Error, LIMIT, Result, api::refusal};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Provider counts are optional. Never infer actual charges from bytes or text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cached: Option<u64>,
}
impl Tokens {
    fn parse(usage: &Value) -> Option<Self> {
        let input = usage["input_tokens"].as_u64()?;
        let output = usage["output_tokens"].as_u64()?;
        if input.checked_add(output)? > u32::MAX as u64
            || usage
                .get("total_tokens")
                .is_some_and(|n| !n.is_null() && n.as_u64() != Some(input + output))
        {
            return None;
        }
        let cached = usage["input_tokens_details"]["cached_tokens"]
            .as_u64()
            .filter(|n| *n <= input);
        Some(Self {
            input,
            output,
            cached,
        })
    }
}

#[derive(Default, Debug)]
pub struct Output {
    pub text: String,
    pub items: Vec<Value>,
    pub usage: Option<Tokens>,
}

#[derive(Default)]
pub struct Parser {
    bytes: usize,
    line: Vec<u8>,
    data: Vec<u8>,
    cr: bool,
    text: String,
    searches: BTreeMap<String, u8>,
}
impl Parser {
    #[cfg(test)]
    pub fn push(
        &mut self,
        input: &[u8],
        emit: impl FnMut(&str) -> Result<()>,
    ) -> Result<Option<Output>> {
        self.push_with_events(input, emit, |_, _| Ok(()))
    }
    pub fn push_with_events(
        &mut self,
        input: &[u8],
        mut emit: impl FnMut(&str) -> Result<()>,
        mut search_event: impl FnMut(&str, Value) -> Result<()>,
    ) -> Result<Option<Output>> {
        self.bytes += input.len();
        if self.bytes > LIMIT {
            return Err(Error::new("budget"));
        }
        for &b in input {
            if self.cr && b == b'\n' {
                self.cr = false;
                continue;
            }
            self.cr = b == b'\r';
            if !self.cr && b != b'\n' {
                self.line.push(b);
                continue;
            }
            if self.line.is_empty() {
                if !self.data.is_empty() {
                    let result = self.event(&mut emit, &mut search_event)?;
                    self.data.clear();
                    if result.is_some() {
                        return Ok(result);
                    }
                }
            } else {
                let line = std::str::from_utf8(&self.line)
                    .map_err(|_| Error::new("interrupted"))?
                    .trim_start_matches('\u{feff}');
                if let Some(s) = line.strip_prefix("data:") {
                    if !self.data.is_empty() {
                        self.data.push(b'\n');
                    }
                    self.data
                        .extend_from_slice(s.strip_prefix(' ').unwrap_or(s).as_bytes());
                }
                self.line.clear();
            }
        }
        Ok(None)
    }
    fn search_event(
        &mut self,
        id: &Value,
        status: &str,
        emit: &mut impl FnMut(&str, Value) -> Result<()>,
    ) -> Result<()> {
        let Some(id) = crate::search::call_id(id) else {
            return Ok(());
        };
        let (stage, kind) = match status {
            "in_progress" => (1, "web_search.started"),
            "searching" => (2, "web_search.searching"),
            "completed" => (4, "web_search.completed"),
            "failed" => (8, "web_search.failed"),
            _ => return Ok(()),
        };
        if !self.searches.contains_key(id) && self.searches.len() >= 128 {
            return Err(Error::new("budget"));
        }
        let seen = self.searches.entry(id.to_owned()).or_default();
        // A terminal stage cannot regress or emit a second terminal event.
        if *seen & (stage | 4 | 8) == 0 && !(*seen & 2 != 0 && stage == 1) {
            *seen |= stage;
            emit(kind, json!({"searchId":id}))?;
        }
        Ok(())
    }
    fn event(
        &mut self,
        emit: &mut impl FnMut(&str) -> Result<()>,
        search_event: &mut impl FnMut(&str, Value) -> Result<()>,
    ) -> Result<Option<Output>> {
        let bad = || Error::new("interrupted");
        if self.data == b"[DONE]" {
            return Err(bad());
        }
        let v: Value = serde_json::from_slice(&self.data).map_err(|_| bad())?;
        let r = &v["response"];
        match v["type"].as_str().ok_or_else(bad)? {
            "response.web_search_call.in_progress" => {
                self.search_event(&v["item_id"], "in_progress", search_event)?
            }
            "response.web_search_call.searching" => {
                self.search_event(&v["item_id"], "searching", search_event)?
            }
            "response.web_search_call.completed" => {
                self.search_event(&v["item_id"], "completed", search_event)?
            }
            "response.web_search_call.failed" => {
                self.search_event(&v["item_id"], "failed", search_event)?
            }
            "response.output_item.added" | "response.output_item.done"
                if v["item"]["type"] == "web_search_call" =>
            {
                self.search_event(
                    &v["item"]["id"],
                    v["item"]["status"].as_str().unwrap_or_default(),
                    search_event,
                )?;
            }
            "response.output_text.delta" | "response.refusal.delta" => {
                let delta = v["delta"].as_str().ok_or_else(bad)?;
                self.text.push_str(delta);
                emit(delta)?;
            }
            "response.cancelled" | "response.incomplete" | "error" | "response.failed" => {
                let mut err = if matches!(v["type"].as_str(), Some("error" | "response.failed")) {
                    refusal(200, r.get("error").unwrap_or(&v))
                } else {
                    Error::new("incomplete")
                };
                err.usage = Tokens::parse(&r["usage"]);
                return Err(err);
            }
            "response.completed" => {
                if !r.is_object() || r.get("status").is_some_and(|s| s != "completed") {
                    return Err(Error::new("incomplete"));
                }
                if !r["error"].is_null() {
                    return Err(refusal(200, &r["error"]));
                }
                let items = match r.get("output") {
                    None => vec![],
                    Some(Value::Array(items)) if items.iter().all(Value::is_object) => {
                        items.clone()
                    }
                    _ => return Err(bad()),
                };
                for item in items.iter().filter(|v| v["type"] == "web_search_call") {
                    self.search_event(
                        &item["id"],
                        item["status"].as_str().unwrap_or_default(),
                        search_event,
                    )?;
                }
                return Ok(Some(Output {
                    text: std::mem::take(&mut self.text),
                    items,
                    usage: Tokens::parse(&r["usage"]),
                }));
            }
            _ => {} // Only the terminal response can authorize a registered tool.
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_events_are_observed_deduped_sanitized_and_split_safe() {
        let frames = [
            json!({"type":"response.web_search_call.searching","item_id":"ws_1","query":"SECRET"}),
            json!({"type":"response.web_search_call.searching","item_id":"ws_1"}),
            json!({"type":"response.web_search_call.in_progress","item_id":"ws_1"}),
            json!({"type":"response.web_search_call.in_progress","item_id":"ws_2"}),
            json!({"type":"response.output_item.done","item":{"type":"web_search_call","id":"ws_1","status":"completed","action":{"query":"SECRET"}}}),
            json!({"type":"response.web_search_call.completed","item_id":"ws_1"}),
            json!({"type":"response.web_search_call.failed","item_id":"ws_2","error":"SECRET"}),
            json!({"type":"response.web_search_call.completed","item_id":"ws_2"}),
            json!({"type":"response.web_search_call.in_progress","item_id":"bad\nID"}),
            json!({"type":"response.completed","response":{"output":[{"type":"web_search_call","id":"ws_1","status":"completed"}]}}),
        ];
        let wire: String = frames
            .iter()
            .map(|f| format!("data: {f}\r\n\r\n"))
            .collect();
        let mut parser = Parser::default();
        let mut observed = Vec::new();
        let mut done = None;
        for byte in wire.bytes() {
            let result = parser
                .push_with_events(
                    &[byte],
                    |_| panic!(),
                    |kind, fields| {
                        observed.push((kind.to_owned(), fields));
                        Ok(())
                    },
                )
                .unwrap();
            if result.is_some() {
                done = result;
            }
        }
        assert!(done.is_some());
        assert_eq!(
            observed,
            vec![
                ("web_search.searching".into(), json!({"searchId":"ws_1"})),
                ("web_search.started".into(), json!({"searchId":"ws_2"})),
                ("web_search.completed".into(), json!({"searchId":"ws_1"})),
                ("web_search.failed".into(), json!({"searchId":"ws_2"})),
            ]
        );
    }
    #[test]
    fn search_event_limits_and_cancellation_propagate() {
        let mut parser = Parser::default();
        let wire =
            b"data: {\"type\":\"response.web_search_call.in_progress\",\"item_id\":\"ws_1\"}\n\n";
        assert_eq!(
            parser
                .push_with_events(wire, |_| Ok(()), |_, _| Err(Error::new("cancelled")))
                .unwrap_err()
                .code,
            "cancelled"
        );
        let mut parser = Parser::default();
        for i in 0..128 {
            let wire = format!(
                "data: {{\"type\":\"response.web_search_call.in_progress\",\"item_id\":\"ws_{i}\"}}\n\n"
            );
            assert!(
                parser
                    .push_with_events(wire.as_bytes(), |_| Ok(()), |_, _| Ok(()))
                    .unwrap()
                    .is_none()
            );
        }
        let wire =
            b"data: {\"type\":\"response.web_search_call.completed\",\"item_id\":\"overflow\"}\n\n";
        assert_eq!(
            parser
                .push_with_events(wire, |_| Ok(()), |_, _| Ok(()))
                .unwrap_err()
                .code,
            "budget"
        );
    }
    #[test]
    fn split_utf8_crlf_and_multiline_events() {
        let raw = ": keepalive\r\ndata: {\"type\":\"response.output_text.delta\",\r\ndata: \"delta\":\"Hello 🌎\"}\r\n\r\ndata: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"output\":[]}}\n\n";
        let mut s = Parser::default();
        let mut text = String::new();
        let mut terminal = None;
        for b in raw.bytes() {
            terminal = s
                .push(&[b], |v| {
                    text.push_str(v);
                    Ok(())
                })
                .unwrap();
        }
        assert_eq!(terminal.unwrap().text, "Hello 🌎");
        assert_eq!(text, "Hello 🌎");
    }
    #[test]
    fn ignores_partial_calls_and_rejects_bad_frames() {
        for data in [
            "[DONE]",
            "{",
            "{}",
            "{\"type\":\"response.incomplete\"}",
            "{\"type\":\"response.completed\"}",
            "{\"type\":\"error\"}",
        ] {
            let mut s = Parser::default();
            assert!(
                s.push(
                    b"data: {\"type\":\"response.output_item.done\"}\n\n",
                    |_| panic!()
                )
                .unwrap()
                .is_none()
            );
            assert!(
                s.push(format!("data: {data}\n\n").as_bytes(), |_| panic!())
                    .is_err()
            )
        }
    }
    #[test]
    fn effort_refusal_in_a_successful_http_stream() {
        let mut s = Parser::default();
        let data = r#"{"type":"response.failed","response":{"error":{"code":"unsupported_value","param":"reasoning.effort"}}}"#;
        let err = s
            .push(format!("data: {data}\n\n").as_bytes(), |_| panic!())
            .unwrap_err();
        assert_eq!(err.code, "unsupported_reasoning_effort");
    }
    #[test]
    fn cumulative_budget() {
        let mut s = Parser::default();
        for _ in 0..8 {
            assert!(
                s.push(&vec![b'a'; LIMIT / 8], |_| panic!())
                    .unwrap()
                    .is_none()
            );
        }
        assert_eq!(s.push(b"b", |_| panic!()).unwrap_err().code, "budget");
    }
}
