use crate::{
    Error, Result,
    auth::Auth,
    protocol::Peer,
    stream::{Output, Parser},
};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::{Instant, timeout_at};

pub(crate) trait Provider {
    // Rotating a live OAuth grant must reach its durable checkpoint even on
    // cancellation. Charge the elapsed time before authorizing any work.
    async fn refresh_for_resume(&mut self) -> Result<()> {
        Ok(())
    }
    async fn authorize_resume(&mut self, _keys: &Value) -> Result<Option<String>> {
        Ok(None)
    }
    async fn catalog(&mut self, peer: &Peer<'_>, deadline: Instant) -> Result<Value>;
    async fn respond(&mut self, body: Value, peer: &Peer<'_>, deadline: Instant) -> Result<Output>;
    // Return specialist replies to the engine for scoped validation. Only the coordinator streams to the host.
    async fn delegate(
        &mut self,
        _requests: Vec<Value>,
        _peer: &Peer<'_>,
        _deadline: Instant,
    ) -> Result<Vec<Result<Output>>> {
        Err(Error::new("unsupported"))
    }
}
pub struct Live {
    pub auth: Auth,
    client: reqwest::Client,
}
pub fn refusal(status: u16, body: &Value) -> Error {
    let details = body.get("error").unwrap_or(body);
    let code = details["code"]
        .as_str()
        .or_else(|| details["type"].as_str())
        .unwrap_or_default();
    let kind = if status == 429
        || [
            "usage_limit_exceeded",
            "insufficient_quota",
            "rate_limit_exceeded",
        ]
        .contains(&code)
    {
        "limit"
    } else if status == 401
        || [
            "invalid_user",
            "invalid_token",
            "token_expired",
            "token_revoked",
            "unauthorized",
        ]
        .contains(&code)
    {
        "unauthorized"
    } else if status == 403
        || [
            "not_eligible",
            "not_authorized",
            "access_denied",
            "permission_denied",
            "route_not_supported",
        ]
        .iter()
        .any(|c| code.contains(c))
    {
        "forbidden"
    } else if matches!(code, "context_length_exceeded" | "context_window_exceeded") {
        "context_limit"
    } else if matches!(
        code,
        "invalid_encrypted_content"
            | "invalid_previous_response_id"
            | "previous_response_not_found"
    ) {
        "context_unavailable"
    } else if matches!(code, "model_not_found" | "model_unavailable") {
        "model_unavailable"
    } else if matches!(
        code,
        "unsupported_image" | "image_input_not_supported" | "vision_not_supported"
    ) {
        "vision_unavailable"
    } else if matches!(
        code,
        "web_search_not_supported" | "web_search_disabled" | "unsupported_web_search"
    ) {
        "web_search_unavailable"
    } else if code == "unsupported_reasoning_effort"
        || (matches!(status, 200 | 400 | 422)
            && details["param"] == "reasoning.effort"
            && (status != 200
                || matches!(
                    code,
                    "unsupported_value"
                        | "unsupported_parameter"
                        | "invalid_value"
                        | "invalid_request_error"
                )))
    {
        "unsupported_reasoning_effort"
    } else if code.contains("unsupported")
        || details["param"]
            .as_str()
            .is_some_and(|p| p.starts_with("tools"))
    {
        "unsupported"
    } else if status >= 500
        || status == 408
        || ["server_error", "unavailable", "timeout"]
            .iter()
            .any(|c| code.contains(c))
    {
        "temporary"
    } else {
        "invalid"
    };
    Error::http(kind, status)
}

pub async fn within<T>(
    peer: &Peer<'_>,
    deadline: Instant,
    f: impl Future<Output = Result<T>>,
) -> Result<T> {
    if Instant::now() >= deadline {
        return Err(Error::new("timeout"));
    }
    tokio::select! {
        biased;
        _=peer.token.cancelled()=>Err(Error::new("cancelled")),
        r=timeout_at(deadline,f)=>r.map_err(|_|Error::new("timeout"))?
    }
}
pub(crate) async fn limited(mut response: reqwest::Response, limit: usize) -> Result<Value> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| Error::new("interrupted"))?
    {
        if bytes.len() + chunk.len() > limit {
            return Err(Error::new("budget"));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| Error::new("invalid"))
}
impl Live {
    fn http() -> reqwest::ClientBuilder {
        reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            // One application dispatch corresponds to one transport attempt.
            // Do not rely on the library's default retry classification.
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(12))
    }

    pub async fn open(name: &str, profile: &str) -> Result<Self> {
        let client = Self::http().build().map_err(|_| Error::new("network"))?;
        let auth = Auth::new(name, profile, client.clone()).await?;
        Ok(Self { auth, client })
    }
    async fn send(
        &mut self,
        request: reqwest::RequestBuilder,
        peer: &Peer<'_>,
        deadline: Instant,
    ) -> Result<reqwest::Response> {
        peer.check()?;
        // Never drop a rotating refresh midway through an exchange. The subsequent
        // model request observes cancellation and time spent refreshing.
        let token = self.auth.access_token().await?;
        Self::authorized(request, &token, peer, deadline).await
    }
    async fn authorized(
        request: reqwest::RequestBuilder,
        token: &str,
        peer: &Peer<'_>,
        deadline: Instant,
    ) -> Result<reqwest::Response> {
        within(peer, deadline, async {
            let response = request
                .bearer_auth(token)
                .timeout(deadline.saturating_duration_since(Instant::now()))
                .send()
                .await
                .map_err(|e| {
                    Error::new(if e.is_timeout() {
                        "timeout"
                    } else if e.is_connect() {
                        "network"
                    } else {
                        "temporary"
                    })
                })?;
            let status = response.status();
            if !status.is_success() {
                let info = limited(response, 65536).await.unwrap_or_default();
                return Err(refusal(status.as_u16(), &info));
            }
            Ok(response)
        })
        .await
    }
}
pub(crate) fn valid_effort(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s != "auto"
        && s != "persistent"
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn visible(value: &Value) -> Result<Value> {
    let mut items = Vec::new();
    if let Some(list) = value["models"].as_array() {
        for entry in list {
            if let (Some(slug), Some(name)) =
                (entry["slug"].as_str(), entry["display_name"].as_str())
                && entry["visibility"] == "list"
                && !slug.is_empty()
                && !name.is_empty()
                && slug.len() <= 256
                && name.len() <= 512
            {
                // This profile's ordered presets govern per-request effort. Support for
                // configuration_update items is a separate, mid-session feature.
                let mut levels = Vec::new();
                if let Some(presets) = entry["supported_reasoning_levels"].as_array() {
                    let mut seen = std::collections::HashSet::new();
                    for level in presets.iter().filter_map(|p| p["effort"].as_str()) {
                        if valid_effort(level) && seen.insert(level) {
                            levels.push(level);
                        }
                    }
                }
                if !levels.contains(&"max") {
                    levels.retain(|v| *v != "ultra");
                }
                let mut model = json!({"slug":slug,"display_name":name,"reasoningEfforts":levels});
                if let Some(default) = entry["default_reasoning_level"].as_str()
                    && levels.contains(&default)
                {
                    model["defaultReasoningEffort"] = json!(default);
                }
                if let Some(window) = entry["context_window"]
                    .as_u64()
                    .filter(|n| (256..=100_000_000).contains(n))
                {
                    model["contextWindowTokens"] = json!(window);
                }
                // Absence is unknown. A model name or an unrelated capability
                // (e.g. parallel function calls) cannot establish entitlement.
                if let Some(inputs) = entry["input_modalities"].as_array()
                    && !inputs.is_empty()
                    && inputs
                        .iter()
                        .all(|v| v.as_str().is_some_and(|s| !s.is_empty()))
                {
                    for (key, modality) in [("text", "text"), ("vision", "image")] {
                        model["capabilities"][key] = json!(inputs.iter().any(|v| v == modality));
                    }
                }
                for (key, field) in [
                    ("webSearch", "supports_web_search"),
                    ("tools", "supports_tools"),
                ] {
                    if let Some(enabled) = entry[field].as_bool() {
                        model["capabilities"][key] = json!(enabled);
                    }
                }
                items.push(model);
            }
        }
    }
    if items.is_empty() {
        return Err(Error::new("no_models"));
    }
    Ok(Value::Array(items))
}
impl Provider for Live {
    async fn refresh_for_resume(&mut self) -> Result<()> {
        self.auth.access_token().await.map(|_| ())
    }
    async fn authorize_resume(&mut self, keys: &Value) -> Result<Option<String>> {
        if keys.is_null() {
            Ok(None)
        } else {
            self.auth.select_notes(keys.clone())
        }
    }
    async fn catalog(&mut self, peer: &Peer<'_>, deadline: Instant) -> Result<Value> {
        let r = self
            .send(
                self.client.get("https://api.openai.com/v1/models"),
                peer,
                deadline,
            )
            .await?;
        visible(&within(peer, deadline, limited(r, 4 * 1024 * 1024)).await?)
    }
    async fn respond(&mut self, body: Value, peer: &Peer<'_>, deadline: Instant) -> Result<Output> {
        peer.check()?;
        let token = self.auth.access_token().await?;
        self.complete(body, &token, peer, deadline, true).await
    }
    async fn delegate(
        &mut self,
        requests: Vec<Value>,
        peer: &Peer<'_>,
        deadline: Instant,
    ) -> Result<Vec<Result<Output>>> {
        peer.check()?;
        if !(1..=2).contains(&requests.len()) {
            return Err(Error::new("invalid_params"));
        }
        let token = self.auth.access_token().await?;
        let mut requests = requests.into_iter();
        let first = self.complete(requests.next().unwrap(), &token, peer, deadline, false);
        if let Some(other) = requests.next() {
            let (left, right) =
                tokio::join!(first, self.complete(other, &token, peer, deadline, false));
            Ok(vec![left, right])
        } else {
            Ok(vec![first.await])
        }
    }
}
impl Live {
    async fn complete(
        &self,
        body: Value,
        token: &str,
        peer: &Peer<'_>,
        deadline: Instant,
        publish: bool,
    ) -> Result<Output> {
        let req = self
            .client
            .post("https://api.openai.com/v1/responses")
            .header("Accept", "text/event-stream")
            .json(&body);
        let mut r = Self::authorized(req, token, peer, deadline).await?;
        within(peer, deadline, async {
            let mut parser = Parser::default();
            while let Some(chunk) = r.chunk().await.map_err(|e| {
                Error::new(if e.is_timeout() {
                    "timeout"
                } else {
                    "interrupted"
                })
            })? {
                if let Some(out) = parser.push_with_events(
                    &chunk,
                    |s| if publish { peer.text(s) } else { peer.check() },
                    |kind, fields| {
                        if publish {
                            peer.event(kind, fields)
                        } else {
                            peer.check()
                        }
                    },
                )? {
                    return Ok(out);
                }
            }
            Err(Error::new("interrupted"))
        })
        .await
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn transport_fails_once_and_keeps_body_out_of_errors() {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
        let peer = Peer {
            id: 1,
            progress: Default::default(),
            events: false,
            token: Default::default(),
            send: &|_| panic!("no response event for a failed dispatch"),
            pending: Default::default(),
        };
        // Only this test relaxes HTTPS, for a loopback listener with a synthetic credential.
        let client = Live::http().https_only(false).no_proxy().build().unwrap();
        for (status, expected) in [
            (None, "temporary"),
            (Some(429), "limit"),
            (Some(503), "temporary"),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/fixture", listener.local_addr().unwrap());
            let task = tokio::spawn(async move {
                let (socket, _) = listener.accept().await.unwrap();
                let mut socket = BufReader::new(socket);
                let mut line = String::new();
                socket.read_line(&mut line).await.unwrap();
                assert!(line.starts_with("POST /fixture "));
                let mut size = None;
                loop {
                    line.clear();
                    assert!(socket.read_line(&mut line).await.unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(length) = line.to_ascii_lowercase().strip_prefix("content-length:")
                    {
                        size = Some(length.trim().parse::<usize>().unwrap());
                    }
                }
                let mut bytes = vec![0; size.unwrap()];
                socket.read_exact(&mut bytes).await.unwrap();
                assert_eq!(bytes, b"synthetic-image");
                if let Some(status) = status {
                    let body = r#"{"error":{"message":"private-result"}}"#;
                    socket.write_all(format!("HTTP/1.1 {status} Error\r\nContent-Length: {}\r\nRetry-After: 0\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
                }
                drop(socket);
                listener
            });
            let deadline = Instant::now() + Duration::from_secs(5);
            let error = Live::authorized(
                client.post(url).body("synthetic-image"),
                "synthetic-token",
                &peer,
                deadline,
            )
            .await
            .unwrap_err();
            assert_eq!(error.code, expected);
            let frame = error.frame(json!(1)).to_string();
            for private in ["synthetic-token", "synthetic-image", "private-result"] {
                assert!(!frame.contains(private));
            }
            // A retry would be queued here or have stalled until the deadline.
            let listener = task.await.unwrap();
            assert!(
                tokio::time::timeout(Duration::from_millis(30), listener.accept())
                    .await
                    .is_err()
            );
        }
    }

    #[test]
    fn catalog_exposes_only_valid_window_sizes() {
        for (value, expected) in [
            (json!(128000), json!(128000)),
            (json!(-1), Value::Null),
            (json!(1), Value::Null),
            (json!("128000"), Value::Null),
        ] {
            let models=visible(&json!({"models":[{"visibility":"list","slug":"demo","display_name":"Demo","context_window":value}]})).unwrap();
            assert_eq!(models[0]["contextWindowTokens"], expected);
        }
    }
    #[test]
    fn catalog_only_reports_explicit_modalities_and_flags() {
        let catalog = visible(&json!({"models":[
            {"visibility":"list","slug":"one","display_name":"One","input_modalities":["text","image"],"supports_web_search":false,"supports_tools":true},
            {"visibility":"list","slug":"two","display_name":"Two","input_modalities":["text"],"supports_web_search":"yes"},
            {"visibility":"list","slug":"three","display_name":"Three","input_modalities":[null]}
        ]})).unwrap();
        assert_eq!(
            catalog[0]["capabilities"],
            json!({"text":true,"vision":true,"webSearch":false,"tools":true})
        );
        assert_eq!(
            catalog[1]["capabilities"],
            json!({"text":true,"vision":false})
        );
        assert!(catalog[2].get("capabilities").is_none());
        assert_eq!(
            refusal(400, &json!({"error":{"code":"unsupported_image"}})).code,
            "vision_unavailable"
        );
        assert_eq!(
            refusal(400, &json!({"error":{"code":"web_search_not_supported"}})).code,
            "web_search_unavailable"
        );
        assert_eq!(
            refusal(429, &json!({"error":{"code":"unsupported_image"}})).code,
            "limit"
        );
    }
    #[test]
    fn ordered_catalog() {
        let catalog = json!({"models":[{"visibility":"hide","slug":"b","display_name":"B"},{"visibility":"list","slug":"c","display_name":"C","extra":1},{"visibility":"list","slug":"a","display_name":"A"}]});
        assert_eq!(
            visible(&catalog).unwrap(),
            json!([{"slug":"c","display_name":"C","reasoningEfforts":[]},{"slug":"a","display_name":"A","reasoningEfforts":[]}])
        );
        assert!(visible(&Value::Null).is_err());
    }
    #[test]
    fn profile_presets_are_filtered_ordered_and_not_inferred() {
        let catalog = json!({"models":[
            {"visibility":"list","slug":"one","display_name":"One",
             "supported_reasoning_levels":[{"effort":"medium","description":"skip"},{"effort":"low"},{"effort":"auto"},{"effort":"ultra"},{"effort":"persistent"},{"effort":"medium"},{"effort":"future_level"},null,{"effort":"bad value"}],
             "default_reasoning_level":"low","supports_reasoning_effort_updates":false},
            {"visibility":"list","slug":"two","display_name":"Two","default_reasoning_level":"high","multi_agent_reasoning_effort":"low"},
            {"visibility":"list","slug":"three","display_name":"Three","supported_reasoning_levels":[{"effort":"low"}],"default_reasoning_level":"other"},
            {"visibility":"list","slug":"four","display_name":"Four","supported_reasoning_levels":"high"}
        ]});
        assert_eq!(
            visible(&catalog).unwrap(),
            json!([
                {"slug":"one","display_name":"One","reasoningEfforts":["medium","low","future_level"],"defaultReasoningEffort":"low"},
                {"slug":"two","display_name":"Two","reasoningEfforts":[]},
                {"slug":"three","display_name":"Three","reasoningEfforts":["low"]},
                {"slug":"four","display_name":"Four","reasoningEfforts":[]}
            ])
        );
    }
    #[test]
    fn classifications() {
        assert_eq!(
            refusal(
                400,
                &json!({"error":{"param":"reasoning.effort","code":"unsupported_value"}})
            )
            .code,
            "unsupported_reasoning_effort"
        );
        assert_eq!(
            refusal(404, &json!({"error":{"code":"model_not_found"}})).code,
            "model_unavailable"
        );
        assert_eq!(
            refusal(429, &json!({"error":{"param":"reasoning.effort"}})).code,
            "limit"
        );
        for (s, k) in [
            (401, "unauthorized"),
            (403, "forbidden"),
            (429, "limit"),
            (503, "temporary"),
            (400, "invalid"),
        ] {
            assert_eq!(refusal(s, &Value::Null).code, k);
        }
        assert_eq!(
            refusal(400, &json!({"error":{"param":"tools[0]"}})).code,
            "unsupported"
        );
    }
}
