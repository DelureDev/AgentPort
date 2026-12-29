//! Member limits narrow a segment. They never increase the run's allowance.
use super::*;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Budget {
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    max_model_calls: Option<u64>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    max_tool_calls: Option<usize>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    max_tool_rounds: Option<u32>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    max_tokens: Option<u64>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    max_context_bytes: Option<usize>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    max_tool_result_bytes: Option<usize>,
}

// Reject explicit nulls and positional arrays, including an empty array.
pub(super) fn from_object<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<Budget>, D::Error> {
    let v = serde_json::Map::<String, Value>::deserialize(d)?;
    let b: Budget = serde_json::from_value(Value::Object(v)).map_err(serde::de::Error::custom)?;
    if b.max_model_calls.is_some_and(|n| !(1..=512).contains(&n))
        || b.max_tool_calls.is_some_and(|n| !(1..=512).contains(&n))
        || b.max_tool_rounds.is_some_and(|n| !(1..=512).contains(&n))
        || b.max_tokens
            .is_some_and(|n| !(1..=1_000_000_000).contains(&n))
        || b.max_context_bytes
            .is_some_and(|n| !(1..=LIMIT).contains(&n))
        || b.max_tool_result_bytes
            .is_some_and(|n| !(1..=RESULTS).contains(&n))
    {
        return Err(serde::de::Error::custom("invalid member limit"));
    }
    Ok(Some(b))
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub(super) struct Segment {
    pub(super) models: usage::Counts,
    pub(super) calls: usize,
    pub(super) rounds: u32,
    pub(super) result_bytes: usize,
}
impl Member {
    pub(super) fn budget_view(&self) -> Value {
        let s = &self.segment;
        let mut v = json!(self.budget.unwrap_or_default());
        v["modelCallsUsed"] = json!(s.models.requests);
        v["toolCallsUsed"] = json!(s.calls);
        v["toolRoundsUsed"] = json!(s.rounds);
        v["resultBytes"] = json!(s.result_bytes);
        v["tokensUsed"] = json!((s.models.reported == s.models.requests).then(|| s.models.total()));
        v
    }

    fn admit(&self, estimate: u64) -> Result<()> {
        let b = self.budget.unwrap_or_default();
        let s = &self.segment;
        if b.max_tool_result_bytes.is_some_and(|n| s.result_bytes > n) {
            return Err(Error::new("agent_result_limit"));
        }
        if let Some(max) = b.max_tokens {
            if s.models.reported != s.models.requests {
                return Err(Error::new("agent_usage_unavailable"));
            }
            if s.models.total() + estimate >= max {
                return Err(Error::new("agent_token_limit"));
            }
        }
        Ok(())
    }

    pub(super) fn admit_model(&self, bytes: usize, tokens: u64) -> Result<()> {
        let b = self.budget.unwrap_or_default();
        if b.max_model_calls
            .is_some_and(|n| self.segment.models.requests >= n)
        {
            return Err(Error::new("agent_model_limit"));
        }
        if b.max_context_bytes.is_some_and(|n| bytes > n) {
            return Err(Error::new("agent_context_limit"));
        }
        if b.max_tokens.is_some_and(|n| tokens >= n) {
            return Err(Error::new("agent_request_too_large"));
        }
        self.admit(tokens)
    }

    pub(super) fn admit_tools(&self, count: usize) -> Result<()> {
        let b = self.budget.unwrap_or_default();
        if b.max_tool_calls.is_some_and(|n| count > n) {
            return Err(Error::new("agent_batch_too_large"));
        }
        if b.max_tool_calls
            .is_some_and(|n| self.segment.calls + count > n)
        {
            return Err(Error::new("agent_call_limit"));
        }
        if b.max_tool_rounds.is_some_and(|n| self.segment.rounds >= n) {
            return Err(Error::new("agent_round_limit"));
        }
        self.admit(0)
    }

    pub(super) fn before_dispatch(&self) -> Result<()> {
        self.admit(0)
    }
}
