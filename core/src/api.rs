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
    pub async fn open(name: &str, profile: &str) -> Result<Self> {
        let client = reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(12))
            .build()
            .map_err(|_| Error::new("network"))?;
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
                items.push(json!({"slug":slug,"display_name":name}));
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
        let req = self
            .client
            .post("https://api.openai.com/v1/responses")
            .header("Accept", "text/event-stream")
            .json(&body);
        let mut r = self.send(req, peer, deadline).await?;
        within(peer, deadline, async {
            let mut parser = Parser::default();
            while let Some(chunk) = r.chunk().await.map_err(|_| Error::new("interrupted"))? {
                if let Some(out) = parser.push(&chunk, |s| peer.text(s))? {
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
    #[test]
    fn ordered_catalog() {
        let catalog = json!({"models":[{"visibility":"hide","slug":"b","display_name":"B"},{"visibility":"list","slug":"c","display_name":"C","extra":1},{"visibility":"list","slug":"a","display_name":"A"}]});
        assert_eq!(
            visible(&catalog).unwrap(),
            json!([{"slug":"c","display_name":"C"},{"slug":"a","display_name":"A"}])
        );
        assert!(visible(&Value::Null).is_err());
    }
    #[test]
    fn classifications() {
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
