//! One action journal for the coordinator and every member. A provider call
//! ID identifies a single entry in the run, including during reconciliation.
use super::*;

const TEAM_V2: &[u8] = b"AgentPort/team-controls/v2\n";
fn corrupt() -> Error {
    Error::new("run_storage")
}

impl Run {
    fn controlled(&self) -> bool {
        self.team.as_ref().is_some_and(teams::Team::controlled)
    }

    // Older cores can inspect and resolve a raw Run without checking its
    // identity first. Make extended checkpoints unreadable to those decoders.
    pub(super) fn encode(&self) -> Result<Vec<u8>> {
        let mut bytes = if self.controlled() {
            TEAM_V2.to_vec()
        } else {
            Vec::new()
        };
        serde_json::to_writer(&mut bytes, self).map_err(|_| corrupt())?;
        Ok(bytes)
    }

    pub(super) fn decode(bytes: &[u8]) -> Result<Self> {
        let v2 = bytes.strip_prefix(TEAM_V2);
        let run: Self = serde_json::from_slice(v2.unwrap_or(bytes)).map_err(|_| corrupt())?;
        if run.controlled() != v2.is_some() {
            return Err(corrupt());
        }
        Ok(run)
    }

    fn transcript(&self, agent: Option<&str>) -> Result<&[Value]> {
        match agent {
            Some(name) => Ok(&self
                .team
                .as_ref()
                .ok_or_else(corrupt)?
                .member(name)?
                .history),
            None => Ok(&self.input),
        }
    }

    pub(super) fn item(&self, entry: &Entry) -> Result<&Value> {
        self.transcript(entry.agent.as_deref())?
            .get(entry.input_index)
            .ok_or_else(corrupt)
    }

    pub(super) fn actor_mut(&mut self, name: &str) -> Result<&mut teams::Member> {
        self.team.as_mut().ok_or_else(corrupt)?.member_mut(name)
    }

    pub(super) fn describe_for(
        &self,
        registry: &registry::Registry,
        call: &Call,
        agent: Option<&str>,
    ) -> Result<Entry> {
        if let Some(name) = agent {
            let member = self.team.as_ref().ok_or_else(corrupt)?.member(name)?;
            if call.name == modes::DELEGATE || !member.allows(&registry.full_name(&call.name)) {
                return Err(Error::new("permission_denied"));
            }
        }
        let mut entry = self.describe(registry, call)?;
        entry.agent = agent.map(str::to_owned);
        // A report from a less privileged member must never induce a silent
        // action by the coordinator. Keep approval mandatory for both roles.
        if self.team.as_ref().is_some_and(teams::Team::has_grants) {
            entry.ask = true;
        }
        Ok(entry)
    }

    pub(super) fn plan_batch(
        &mut self,
        registry: &registry::Registry,
        agent: Option<&str>,
        output: Vec<Value>,
        calls: &[Call],
    ) -> Result<()> {
        if self.calls.len() + calls.len() > MAX_ENTRIES {
            return Err(Error::new("history_limit"));
        }
        let limit = self.team.as_ref().and_then(teams::Team::repeat_limit);
        let mut repeats = BTreeMap::new();
        let mut reconciled = HashSet::new();
        let mut keys = HashSet::new();
        for prior in &self.calls {
            if let Some(key) = &prior.operation_key {
                keys.insert((prior.name.clone(), key.clone()));
            }
            if limit.is_some() || prior.resolved {
                let args: Value = serde_json::from_str(
                    self.item(prior)?["arguments"]
                        .as_str()
                        .ok_or_else(corrupt)?,
                )
                .map_err(|_| corrupt())?;
                let key = (prior.name.clone(), fingerprint(&args));
                if prior.resolved {
                    reconciled.insert(key.clone());
                }
                *repeats.entry(key).or_insert(0usize) += 1;
            }
        }
        let offset = self.transcript(agent)?.len();
        let round = if let Some(name) = agent {
            self.calls
                .iter()
                .rev()
                .find(|e| e.agent.as_deref() == Some(name))
                .map_or(1, |e| e.round + 1)
        } else {
            self.round
        };
        let mut entries = Vec::new();
        let mut items = Vec::new();
        for item in output.into_iter().filter(replayable) {
            if item["type"] == "function_call" {
                let call = &calls[entries.len()];
                let mut entry = self.describe_for(registry, call, agent)?;
                let action = (entry.name.clone(), fingerprint(&call.args));
                let count = repeats.entry(action.clone()).or_default();
                if entry
                    .operation_key
                    .as_ref()
                    .is_some_and(|key| !keys.insert((entry.name.clone(), key.clone())))
                    || reconciled.contains(&action)
                    || limit.is_some_and(|n| *count > n)
                {
                    return Err(Error::new("duplicate_operation"));
                }
                *count += 1;
                entry.independent = registry.independent(&entry);
                entry.input_index = offset + items.len();
                entry.round = round;
                entries.push(entry);
            }
            items.push(item)
        }
        validate_json(&Value::Array(items.clone()))?;
        if let Some(name) = agent {
            let team = self.team.as_ref().ok_or_else(corrupt)?;
            let previous: usize = team
                .stages
                .iter()
                .flatten()
                .flat_map(|m| &m.history)
                .map(|v| v.to_string().len())
                .sum();
            if previous + items.iter().map(|v| v.to_string().len()).sum::<usize>() > LIMIT {
                return Err(Error::new("history_limit"));
            }
            self.actor_mut(name)?.history.extend(items);
        } else {
            self.input.extend(items);
        }
        self.calls.extend(entries);
        Ok(())
    }

    pub(super) fn record(&mut self, index: usize, value: &Value) -> Result<()> {
        validate_json(value)?;
        let encoded = value.to_string();
        let size = encoded.len();
        if size > RESULTS || self.result_bytes + size > LIMIT {
            return Err(Error::new("result_limit"));
        }
        let entry = &self.calls[index];
        let output =
            json!({"type":"function_call_output","call_id":entry.call_id,"output":encoded});
        if let Some(name) = entry.agent.clone() {
            let member = self.actor_mut(&name)?;
            member.charge_result(size);
            member.history.push(output);
        } else {
            self.input.push(output);
        }
        self.result_bytes += size;
        self.calls[index].state = State::Completed;
        self.calls[index].ended_at_ms = Some(timestamp());
        Ok(())
    }
}
