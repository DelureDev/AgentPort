//! Only terminal provider counts are metered. Serialized-size estimates drive
//! admission and context display, never the reported consumption.
use super::*;
use crate::stream::{Output, Tokens};

pub(in crate::engine) fn validate_usage_options(params: &Value) -> Result<()> {
    for key in ["maxTokens", "contextWindowTokens", "autoCompact"] {
        if params.get(key).is_some_and(Value::is_null) {
            return Err(invalid());
        }
    }
    Ok(())
}

#[derive(Default, Deserialize, Serialize, Clone, Copy)]
pub(in crate::engine) struct Counts {
    pub(super) requests: u64,
    pub(super) reported: u64,
    input: u64,
    output: u64,
    cached: u64,
    missing_cache: bool,
}
impl Counts {
    pub(super) fn record(&mut self, usage: Option<Tokens>) {
        if let Some(t) = usage {
            self.reported += 1;
            self.input += t.input;
            self.output += t.output;
            self.cached += t.cached.unwrap_or(0);
            self.missing_cache |= t.cached.is_none();
        }
    }
    pub(super) fn add(&mut self, other: Self) {
        self.requests += other.requests;
        self.reported += other.reported;
        self.input += other.input;
        self.output += other.output;
        self.cached += other.cached;
        self.missing_cache |= other.missing_cache;
    }
    pub(super) fn total(&self) -> u64 {
        self.input + self.output
    }
    pub(super) fn view(&self) -> Value {
        let cached = (self.reported > 0 && !self.missing_cache && self.reported == self.requests)
            .then_some(self.cached);
        json!({"requests": self.requests, "reportedRequests":self.reported,
            "inputTokens":self.input, "outputTokens": self.output, "cachedInputTokens": cached,
            "totalTokens":self.total()})
    }
}

#[derive(Default, Deserialize, Serialize, Clone)]
pub(super) struct Usage {
    #[serde(skip)]
    segment_models: BTreeMap<String, Counts>,
    pub(super) totals: Counts,
    coordinator: Counts,
    segment: Counts,
    specialists: BTreeMap<String, Counts>,
    pub(super) catalog: Option<u64>,
    estimate: u64,
    compactions: u32,
    #[serde(skip)]
    pub(super) trimmed: usize,
    token_blocked: bool,
    pub(super) window_blocked: bool,
}

impl Usage {
    fn update(&mut self, model: Option<&str>, child: Option<&str>, update: impl Fn(&mut Counts)) {
        update(&mut self.totals);
        update(&mut self.segment);
        if let Some(slug) = model {
            update(self.segment_models.entry(slug.to_owned()).or_default());
        }
        match child {
            Some(id) => update(self.specialists.entry(id.to_owned()).or_default()),
            None => update(&mut self.coordinator),
        }
    }

    pub(super) fn start(&mut self, model: Option<&str>, child: Option<&str>) {
        self.update(model, child, |meter| meter.requests += 1);
    }

    pub(super) fn record(
        &mut self,
        model: Option<&str>,
        child: Option<&str>,
        result: &Result<Output>,
    ) {
        let usage = match result {
            Ok(out) => out.usage,
            Err(e) => e.usage,
        };
        self.update(model, child, |meter| meter.record(usage));
    }

    pub(super) fn team_attempts(&self) -> u64 {
        self.specialists
            .values()
            .map(|counts| counts.requests)
            .sum()
    }

    pub(super) fn reset(&mut self, window: Option<u64>) {
        self.segment_models.clear();
        self.segment = Counts::default();
        self.estimate = 0;
        self.catalog = window;
        self.token_blocked = false;
        self.window_blocked = false;
    }
}

impl Run {
    fn window(&self) -> Option<u64> {
        match (self.limits.window, self.usage.catalog) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
    pub(super) fn report(&self, full: bool) -> Value {
        let u = &self.usage;
        let window = self.window();
        let source = if window.is_none() {
            "unknown"
        } else if window == self.limits.window {
            "override"
        } else {
            "catalog"
        };
        let percent = window.map(|n| (u.estimate * 1000 / n) as f64 / 10.0);
        let mut warnings = Vec::new();
        if u.totals.requests != u.totals.reported {
            warnings.push("usage_unavailable");
        }
        if u.window_blocked || percent.is_some_and(|p| p >= 100.0) {
            warnings.push("context_limit");
        } else if percent.is_some_and(|p| p >= 80.0) {
            warnings.push("context_near_limit");
        }
        if u.compactions > 0 {
            warnings.push("context_compacted");
        }
        if let Some(max) = self.limits.max_tokens {
            if u.token_blocked || u.segment.total() >= max {
                warnings.push("token_limit");
            } else if u.segment.total() * 5 >= max * 4 {
                warnings.push("tokens_near_limit");
            }
        }
        let mut report = json!({"model":self.selection.model, "runId": (!self.chat).then_some(&self.id),
            "totals":u.totals.view(),"coordinator":u.coordinator.view(),"segment":u.segment.view(),
            "maxTokens":self.limits.max_tokens,
            "remainingTokens":self.limits.max_tokens.filter(|_| u.segment.reported == u.segment.requests)
                .map(|n| n.saturating_sub(u.segment.total())),
            "context":{"estimatedInputTokens":u.estimate,"windowTokens":window,"percent":percent,"source":source},
            "compactions":u.compactions,"warnings":warnings});
        if full {
            report["specialists"] = Value::Array(
                u.specialists
                    .iter()
                    .map(|(id, c)| {
                        let mut v = c.view();
                        v["callId"] = json!(id);
                        if let Some(team) = &self.team {
                            team.annotate(id, &mut v);
                        }
                        v
                    })
                    .collect(),
            );
        }
        report
    }
    // Persist the attempt before the network boundary. A process loss may
    // overcount attempts but never makes an unknown charge look like zero.
    pub(super) fn start_model(&mut self, child: Option<usize>) {
        self.usage.start(
            self.selection.model.as_deref(),
            child.map(|i| self.calls[i].call_id.as_str()),
        );
    }

    pub(super) fn record_model(&mut self, child: Option<usize>, result: &Result<Output>) {
        self.usage.record(
            self.selection.model.as_deref(),
            child.map(|i| self.calls[i].call_id.as_str()),
            result,
        );
    }
    pub(super) fn emit_usage(&self, peer: &Peer<'_>) -> Result<()> {
        if !self.chat
            && (self.usage.segment.reported != 0
                || self.limits.max_tokens.is_some()
                || self.window().is_some()
                || self.limits.auto_compact)
        {
            peer.event("usage.updated", json!({"usage":self.report(false)}))?;
        }
        Ok(())
    }
    pub(super) fn admit(&mut self, estimate: u64) -> Result<()> {
        if let Some(max) = self.limits.max_tokens {
            let segment = self.usage.segment;
            if segment.requests != segment.reported {
                return Err(Error::new("usage_unavailable"));
            }
            if segment.total() + estimate >= max {
                self.usage.token_blocked = true;
                return Err(Error::new("token_limit"));
            }
        }
        Ok(())
    }
    pub(super) fn check_specialists(&mut self, requests: &[Value]) -> Result<()> {
        let mut total = 0;
        for body in requests {
            let n = estimate(body.to_string().len());
            if self.window().is_some_and(|w| n >= w) {
                self.usage.window_blocked = true;
                return Err(Error::new("context_limit"));
            }
            total += n;
        }
        self.admit(total)
    }
}

pub(super) fn estimate(bytes: usize) -> u64 {
    (bytes as u64).div_ceil(3)
}

impl Engine {
    pub fn get_usage(&self, params: Value) -> Result<Value> {
        if params.as_object().is_none_or(|obj| !obj.is_empty()) {
            return Err(invalid());
        }
        let mut report = self.last_usage.clone();
        if report.is_object() {
            report["byModel"] = Value::Array(
                self.model_usage
                    .iter()
                    .map(|(model, counts)| {
                        let mut item = counts.view();
                        item["model"] = json!(model);
                        item
                    })
                    .collect(),
            );
        }
        Ok(report)
    }
    pub(super) fn collect_usage(&mut self, r: &Run) {
        for (model, counts) in &r.usage.segment_models {
            self.model_usage
                .entry(model.clone())
                .or_default()
                .add(*counts);
        }
        self.last_usage = r.report(true);
    }
}

// Reduction only affects the next model input. The encrypted journal retains
// all original arguments, receipts, output strings and operation keys.
impl Run {
    pub(super) fn project(&mut self, body: &mut Value, referenced: &HashSet<String>) -> Result<()> {
        let bytes = body.to_string().len();
        let ceiling = self.window().map_or(self.limits.context as u64, |w| {
            (w * 3).min(self.limits.context as u64)
        });
        let target = (ceiling * 4 / 5) as usize;
        self.usage.trimmed = 0;
        if self.limits.auto_compact && bytes >= target {
            let input = body["input"].as_array_mut().ok_or_else(invalid)?;
            let mut size = bytes;
            let mut changed = false;
            if self.chat || self.session.is_some() {
                // Remove only complete earlier turns, including any associated
                // function pairs and opaque items. Retain the current user turn.
                let start = usize::from(self.notes.is_some());
                let mut keep = start;
                for (i, item) in input.iter().enumerate().skip(start + 1) {
                    size = size.saturating_sub(input[i - 1].to_string().len() + 1);
                    if item["role"] == "user" {
                        keep = i;
                        if size < target {
                            break;
                        }
                    }
                }
                if keep > start {
                    input.drain(start..keep);
                    self.usage.trimmed = keep - start;
                    changed = true;
                }
            } else {
                // Compact only host-reviewed independent reads and delegates.
                // Keep the entire most recent round, and never elide a write.
                let eligible: HashSet<_> = self
                    .calls
                    .iter()
                    .filter(|e| {
                        e.agent.is_none()
                            && !referenced.contains(&e.call_id)
                            && (e.independent || e.delegate)
                            && e.round < self.round
                            && e.state == State::Completed
                            && !e.resolved
                            && e.operation_key.is_none()
                    })
                    .map(|e| e.call_id.as_str())
                    .collect();
                for item in input {
                    if size < target {
                        break;
                    }
                    if item["type"] != "function_call_output"
                        || !item["call_id"]
                            .as_str()
                            .is_some_and(|id| eligible.contains(id))
                    {
                        continue;
                    }
                    let Some(output) = item["output"].as_str() else {
                        continue;
                    };
                    if output.len() <= 512 || output.starts_with("{\"sameResultAsCallId\":") {
                        continue;
                    }
                    let summary = json!({"agentportTruncated":true,"originalBytes":output.len(),
                        "prefix":output.chars().take(128).collect::<String>()})
                    .to_string();
                    if summary.len() < output.len() {
                        size = size.saturating_sub(output.len() - summary.len());
                        item["output"] = json!(summary);
                        changed = true;
                    }
                }
            }
            if changed && referenced.is_empty() {
                self.usage.compactions += 1;
            }
        }
        if !referenced.is_empty() {
            self.usage.compactions += 1;
        }
        self.context_bytes = if self.limits.auto_compact && bytes >= target {
            body.to_string().len()
        } else {
            bytes
        };
        self.usage.estimate = estimate(self.context_bytes);
        if self.context_bytes > self.limits.context
            || self.window().is_some_and(|w| self.usage.estimate >= w)
        {
            self.usage.window_blocked = true;
            return Err(Error::new("context_limit"));
        }
        Ok(())
    }
    pub(super) fn include_image(&mut self, tokens: u64) -> Result<()> {
        self.usage.estimate += tokens;
        if self.window().is_some_and(|w| self.usage.estimate >= w) {
            return Err(Error::new("context_limit"));
        }
        Ok(())
    }
    pub(super) fn admit_coordinator(&mut self) -> Result<()> {
        self.admit(self.usage.estimate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_projection_preserves_writes_opaque_items_and_the_latest_read() {
        let q: Turn = serde_json::from_value(
            json!({"text":"test","autoCompact":true,"contextWindowTokens":1300}),
        )
        .unwrap();
        let mut r = Run::new(
            Limits::new(&q, true).unwrap(),
            false,
            vec![
                json!({"role":"user","content":"keep task"}),
                json!({"type":"reasoning","encrypted_content":"opaque"}),
            ],
            String::new(),
            Selection::default(),
            None,
            Value::Null,
        );
        for (name, round, independent, len) in [
            ("write", 1, false, 800),
            ("old", 2, true, 2000),
            ("new", 3, true, 700),
        ] {
            r.input
                .push(json!({"type":"function_call","call_id":name,"arguments":"{}"}));
            let mut entry = Entry::new(
                &Call {
                    id: name.into(),
                    name: name.into(),
                    args: json!({}),
                },
                format!("local.{name}"),
                json!({}),
                None,
                false,
            );
            entry.independent = independent;
            entry.round = round;
            r.calls.push(entry);
            r.record(r.calls.len() - 1, &json!("x".repeat(len)))
                .unwrap();
        }
        r.round = 3;
        let before = r.input.clone();
        let projection = r.request(&json!([{"tools":[]}])).unwrap();
        assert_eq!(r.input, before);
        let input = &projection["input"];
        for i in [0, 1, 2, 3, 4, 6, 7] {
            assert_eq!(input[i], before[i]);
        }
        assert!(
            input[5]["output"]
                .as_str()
                .unwrap()
                .contains("agentportTruncated")
        );
        assert_eq!(r.usage.compactions, 1);
    }
}
