//! Model requests in a stage may run together. External calls pass through the
//! same durable dispatch and reconciliation path as coordinator actions.
use super::*;

impl Run {
    fn stage_requests(
        &mut self,
        stage: usize,
        pending: &[usize],
        defs: &Value,
        registry: &registry::Registry,
    ) -> Result<Vec<Value>> {
        if self.used_calls + pending.len() > self.limits.calls {
            return Err(Error::new("call_limit"));
        }
        if self.result_bytes > self.limits.results {
            return Err(Error::new("result_limit"));
        }
        let team = self.team.as_mut().unwrap();
        let mut input = vec![self.input[0].clone()];
        team.add_context(&mut input, stage);
        let mut requests = Vec::new();
        let mut estimate = 0;
        for &i in pending {
            let member = &mut team.stages[stage][i];
            let body = member.request(input.clone(), defs, registry);
            let bytes = body.to_string().len();
            let tokens = usage::estimate(bytes);
            if bytes > self.limits.context
                || [member.window, self.limits.window]
                    .into_iter()
                    .flatten()
                    .any(|w| tokens >= w)
            {
                self.usage.window_blocked = true;
                return Err(Error::new("context_limit"));
            }
            member
                .admit_model(bytes, tokens)
                .inspect_err(|err| member.error = Some(err.code.into()))?;
            estimate += tokens;
            requests.push(body);
        }
        // No member starts until the entire pair fits both sets of limits.
        self.admit(estimate)?;
        for &i in pending {
            let a = &mut self.team.as_mut().unwrap().stages[stage][i];
            self.usage
                .start(a.selection.model.as_deref(), Some(&a.call_id));
            a.segment.models.requests += 1;
            a.state = State::Sent;
            a.error = None;
            self.used_calls += 1;
        }
        Ok(requests)
    }

    fn accept_member(
        &mut self,
        member: (usize, usize),
        outcome: Result<Output>,
        registry: &registry::Registry,
        schemas: &BTreeMap<String, jsonschema::Validator>,
        seen: &mut HashSet<String>,
    ) -> Result<&'static str> {
        let (stage, index) = member;
        let a = &mut self.team.as_mut().unwrap().stages[stage][index];
        self.usage
            .record(a.selection.model.as_deref(), Some(&a.call_id), &outcome);
        a.segment.models.record(match &outcome {
            Ok(out) => out.usage,
            Err(e) => e.usage,
        });
        let out = outcome?;
        let calls = batch(&out.items, schemas, seen)?;
        if calls.is_empty() {
            a.accept(out, &mut self.result_bytes)?;
            return Ok("agent.completed");
        }
        let name = a.name.clone();
        a.state = State::Planned;
        self.plan_batch(registry, Some(&name), out.items, &calls)?;
        Ok("agent.tools_requested")
    }
}

impl Engine {
    pub(in crate::engine::runs) async fn run_team(
        &self,
        r: &mut Run,
        peer: &Peer<'_>,
        end: Instant,
        provider: &mut impl Provider,
        defs: &Value,
        schemas: &BTreeMap<String, jsonschema::Validator>,
    ) -> Result<()> {
        let mut seen: HashSet<_> = r.calls.iter().map(|e| e.call_id.clone()).collect();
        r.team.as_ref().unwrap().reserve_ids(&mut seen);
        for stage in 0..r.team.as_ref().unwrap().stages.len() {
            loop {
                let pending: Vec<_> = r.team.as_ref().unwrap().stages[stage]
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| a.output.is_none().then_some(i))
                    .collect();
                if pending.is_empty() {
                    break;
                }
                boundary(peer, end)?;
                // A restart may find approved or partially executed batches.
                // Never ask the model to regenerate an outstanding operation.
                if r.calls.iter().any(|e| e.agent.is_some() && e.pending()) {
                    self.finish_batch(r, schemas, peer, end, provider).await?;
                    continue;
                }
                let requests = r.stage_requests(stage, &pending, defs, &self.registry)?;
                self.checkpoint(r, peer)?;
                for &i in &pending {
                    peer.event(
                        "agent.started",
                        r.team.as_ref().unwrap().stages[stage][i].fields(),
                    )?;
                }
                let deadline = r.model_end(end);
                let replies = provider.delegate(requests, peer, deadline).await;
                let outcomes = match replies {
                    Ok(items) if items.len() == pending.len() => items,
                    other => {
                        let code = other.err().unwrap_or(Error::new("interrupted")).code;
                        pending.iter().map(|_| Err(Error::new(code))).collect()
                    }
                };
                let first = r.calls.len();
                let mut events = Vec::new();
                let mut failure: Option<Error> = None;
                // Validate both responses before a single tool can be sent.
                // A terminal validation failure takes precedence over a retryable
                // sibling failure, without losing the known work of either member.
                for (i, outcome) in pending.into_iter().zip(outcomes) {
                    let result =
                        r.accept_member((stage, i), outcome, &self.registry, schemas, &mut seen);
                    let a = &mut r.team.as_mut().unwrap().stages[stage][i];
                    let kind = match result {
                        Ok(kind) => kind,
                        Err(err) => {
                            let err = modes::model_error(err, deadline, end);
                            a.error = Some(err.code.into());
                            a.state = State::Planned;
                            if failure
                                .as_ref()
                                .is_none_or(|prior| priority(err.code) > priority(prior.code))
                            {
                                failure = Some(err);
                            }
                            "agent.failed"
                        }
                    };
                    events.push((kind, a.fields()));
                }
                if peer.check().is_err() && !peer.progress.borrow().disconnected {
                    failure = Some(Error::new("cancelled"));
                }
                // A failed pair must already be terminal on disk before emitting
                // any events. Otherwise a disconnected host could resume a valid
                // sibling's queued write from a rejected group.
                if let Some(err) = &failure
                    && priority(err.code) >= 2
                {
                    r.stop(err.code);
                }
                self.checkpoint(r, peer)?;
                let announced = (|| {
                    r.emit_usage(peer)?;
                    for (kind, fields) in events {
                        peer.event(kind, fields)?;
                    }
                    if r.status == "running" {
                        for e in &r.calls[first..] {
                            peer.event("tool.requested", e.fields())?;
                        }
                    }
                    Ok(())
                })();
                if let Some(err) = failure {
                    return Err(err);
                }
                announced?;
                peer.check()?;
            }
        }
        Ok(())
    }
}

fn priority(code: &str) -> u8 {
    match code {
        "cancelled" => 3,
        "limit" => 1,
        "temporary" | "timeout" | "model_timeout" | "network" | "connection_lost" | "closed"
        | "interrupted" | "unauthorized" | "reauth_required" => 0,
        _ => 2,
    }
}
