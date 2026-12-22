use crate::{Error, LIMIT, Result, api::refusal};
use serde_json::Value;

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
}
impl Parser {
    pub fn push(
        &mut self,
        input: &[u8],
        mut emit: impl FnMut(&str) -> Result<()>,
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
                    let result = self.event(&mut emit)?;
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
    fn event(&mut self, emit: &mut impl FnMut(&str) -> Result<()>) -> Result<Option<Output>> {
        let bad = || Error::new("interrupted");
        if self.data == b"[DONE]" {
            return Err(bad());
        }
        let v: Value = serde_json::from_slice(&self.data).map_err(|_| bad())?;
        let r = &v["response"];
        match v["type"].as_str().ok_or_else(bad)? {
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
