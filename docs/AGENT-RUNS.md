# Running and recovering a multi-step task

**Requires AgentPort 0.4.0 or later.** [Per-request reasoning effort](PROTOCOL.md#reasoning-effort) requires 0.5.0. Ultra and extended limits require 0.6.0. Use the [signed SDK with its bundled core](SIGNING.md). [Interactive example](../examples/README.md#long-running-agent-cli) · [Wire format](PROTOCOL.md#agent-runs) · [Migration](GUIDE.md#upgrade-from-031)

A run starts with a fresh task and leaves chat history alone. Give the user a choice about sending context and spending their provider allowance. For changes, show the destination, exact arguments and consequences at every approval. Never let a model approve its own request.

Pass a [team](TEAMS.md) to `run` for named specialists. Members have no tools by default. In 0.8.1, the host can grant exact tools and narrow each member’s budget. Members share call, time, result, context and token limits. The plan stays fixed through resumes. In a team with grants, members and coordinator require per-call approval even for an `allow` tool.

[Token budgets and context compaction](USAGE.md) are available from 0.7.0. Watch `usage.updated` alongside tool events. A pause for `token_limit` or `usage_unavailable` requires explicit review and resume. Each resume starts a new token budget. The task retains its overall usage.

## Pick a budget

| Scenario | Tool rounds | Calls | Timeout | Suggested policy |
| --- | ---: | ---: | ---: | --- |
| Short question or lookup | 3 | 16 | 120 s | Defaults, memory only. Use `chat` for a conversation without tools. |
| Analysis over paged reads | 10 | 32 | 300 s | Narrow queries, explicit independent reads, optional duplicate compaction |
| Long task with changes | 20 | 64 | 600 s | Protected checkpoints, separate read/write grants, explicit approval, operation key and external receipt |

A round is one completed model response with one or more calls. The default allows up to four coordinator requests. The maximum per segment is 512 calls and 512 tool rounds plus a final answer request. A model can finish earlier. A further validated tool batch on the final request pauses before dispatch. A batch that would exceed the call allowance also pauses as a whole. Nothing schedules a new paid request after a pause.

An explicit resume renews time, tool rounds and calls for that segment. It inherits the previous limits unless overridden. A pending batch consumes one round and only its remaining calls. Increase the call limit if that batch would still exceed it. Round numbers and the cumulative call count continue across segments. The task retains up to 2048 journal entries. The provider may enforce smaller limits or charge for the full input each time.

### Longer tasks

Give each start or resume its own time and call budget. For example, `timeout_ms=3600000, model_timeout_ms=300000, max_tool_rounds=80, max_tool_calls=160` gives the task one hour and allows five minutes for each model response. The maximum segment time is 24 hours. Individual MCP timeouts and context limits still apply. Use `persist=True` for recovery after a process exit.

Three consecutive identical batches and results trigger a pause if the coordinator requests the same actions again. Inspect `no_progress` before authorizing a retry. For intentional polling, set `max_stagnant_rounds` to a larger number or zero. Keep a finite time budget.

### When to select Ultra

For independent analysis tasks, select an explicit model that lists `ultra` and pass `reasoning_effort="ultra"`. AgentPort runs the coordinator and up to two concurrent tool-free specialists at `max` on that model. Each specialist request uses plan allowance and one call from the shared budget. The coordinator can also finish without delegating. [See the protocol](PROTOCOL.md#ultra) for events, data flow and recovery.

## Start and observe

This Python example assumes a connected client and a reviewed MCP configuration. The application supplies `confirm_exact_action`. Use the actual model slug selected from `list_models()`.

```python
from agentport import AgentPortError

async def run_task(client, config, model, task, confirm_exact_action):
    await client.configure(config)
    client.on_approval(confirm_exact_action)
    client.on_event(lambda e: print(e["seq"], e["type"], e.get("name", "")))
    try:
        return await client.run(
            task, model=model, max_tool_rounds=20, max_tool_calls=64,
            timeout_ms=600000, persist=True,
        )
    except AgentPortError as error:
        run_id = error.data.get("runId")
        if run_id:
            state = await client.get_run(run_id)
            print(state["status"], state["reason"], state["recovery"])
        raise
```

Keep the ID from `run.started`. Use `await client.pause(run_id)` or `await client.cancel(run_id)` from the same client while the task is running. Wait for the original operation to settle. Pause stops at a safe boundary, so an approval, model request or tool already in progress may finish first. A completed answer can win that race. Cancellation interrupts waiting and cannot roll back external effects. Closing the pipe can interrupt work too. A blocked rotating credential refresh finishes before cancellation takes effect.

Use `runId` to group events and `callId` to update each row. Within one round, different calls can complete in either order. Map qualified names to reviewed labels in your app. Never predict unobserved steps. Text deltas are provisional public model output and may repeat private data. Use the final answer once. Progress carries no raw tool arguments, results, operation keys or hidden reasoning. Keep approvals and explicit recovery views private.

## Resume after interruption

1. Reopen the same app name and profile as the same account. Only one core can hold the profile lock. Restore the original reviewed configuration, local handlers, approval callback and any host binding.
2. Use `await client.list_runs()` and `await client.get_run(run_id)`. An interrupted durable run is classified on read. A completed result is available as `answer` even if the client missed the final frame. A lost client cannot recover an in-memory run after process exit.
3. Check `resumable`, `reason` and `recovery`. Resolve uncertainty before authorizing more work. For a provider limit, wait until usage is available. In a paused client, call `await client.resume_after_limit()` to release its generation gate. This makes no model request.
4. Only after explicit user intent, call `await client.resume(run_id, timeout_ms=600000)`. The original task, instructions, model, completed calls, outputs and opaque provider context are replayed. A pending tool batch is processed first. Prior approval cannot bypass a current `ask` decision.
5. Review the final answer and verify external changes. Use `await client.delete_run(run_id)` for deletion. This does not cancel external work.

A resume checks the active grant, selected note values, complete tool definitions, permissions, server configuration, stdio executable digest, reported server identity and a fresh MCP catalog. A configuration mismatch blocks the segment. Never relax permissions to force recovery. For inline handlers, persistent runs require a stable `tool_identity` on start and resume. Change it with the handler version or resource. For MCP, also bind external tenant, script, profile or data-source revisions using this field. Paths and catalog identity alone cannot detect an edited script, a new tenant behind a URL or a changed database behind a profile. Independently confirm the destination before approving a write.

## Reconcile a missing result

An external server can commit and lose the reply. The whole validated batch is checkpointed before its first dispatch. Each call goes through planned, optional approval, approved and sent states. The sent checkpoint precedes the transport attempt. It can therefore overestimate what reached the server. Confirmed outputs are checkpointed before continuing. On interruption, a sent call without a saved result becomes `unknown`. A confirmed denial or tool failure stops the task. Even an error response does not prove that the server rolled back.

An unknown result blocks both tool dispatch and model generation, including after cancellation or restart. The core never retries the action automatically. A cancelled task remains terminal even after reconciliation. For servers that accept idempotency keys, configure the existing key argument on the mutating tool. For example, include the following members in a reviewed configuration.

```json
{
  "operationKeys": {"orders.submit": "request_id"},
  "permissions": {"orders.submit": "ask", "orders.status": "ask"}
}
```

The model or application workflow must supply the original key in the arguments. The core requires a nonempty string, records it and rejects reuse for the same qualified tool in the task, even with a new call ID. The normal approval must check that the key belongs to the reviewed operation. Use separate keys for different mutations. A preview tool may return the key used by its matching write. There is no implicit injection into a signed payload.

An application can implement a status adapter without another model request. This example assumes a trusted status tool whose receipt includes the operation key and a durable identifier. The host supplies the exact expected values and verifies the target, principal, payload and authoritative terminal state. Check the real server contract before adapting this code.

```python
async def reconcile(client, run_id, call_id, verify_receipt):
    state = await client.get_run(run_id)
    call = next(c for c in state["calls"] if c["callId"] == call_id)
    if call["state"] != "unknown" or call["name"] != "orders.submit":
        raise ValueError("Unexpected call")
    key = call["operationKey"]
    receipt = await client.call_tool("orders.status", {"request_id": key})
    result = verify_receipt(key, receipt)  # raise on missing, pending or mismatched evidence
    return await client.resolve_run(run_id, call_id, result)
```

`resolve_run` accepts the host's verified result for exactly one unknown call. It does not execute the tool or contact the provider. A receipt must be suitable to send back to the model. The core cannot independently verify arbitrary business semantics. If there is no trustworthy status mechanism, stop and ask the user to reconcile against the target system. Leave the task blocked if the outcome is uncertain. A fresh task, another profile or a different key can still cause a duplicate. **There is no general exactly-once guarantee.**

For a team, also verify the journal entry’s `agent` and the configured destination. A reconciled result goes to the requesting member or coordinator. In a team with member grants, each unsent action needs fresh approval after a restart. Teams without member grants retain the host’s configured `ask`, `allow` and `deny` policies. A verified receipt does not restart the task or undo cancellation. [Team recovery](TEAMS.md#inspect-and-recover) explains how to distinguish a renewable budget from a plan that cannot proceed.

## Context, storage and cleanup

The coordinator receives the original input, member reports and its own tool history. Each member receives its own tool exchanges and completed earlier reports. History grows with every round and repeated transmission can cost more than linear growth in total input. Use projections, pagination and small structured receipts. Keep operation IDs, references, versions and statuses. The core measures serialized bytes. Provider token limits apply separately. A validated result over the chosen cumulative allowance is recorded and pauses before more work. One result over 1 MiB, an invalid result or a suspected credential cannot safely be replayed and can require reconciliation. A hard bound of 8 MiB applies to total raw accepted results.

`compact=True` replaces identical repeated output strings in the provider request with a smaller `{"sameResultAsCallId":"…"}` reference to the retained original where useful. The original journal, arguments, approvals, all distinct receipts and provider reasoning envelopes stay intact. The model sees this explicit reference. No summarizer or extra inference runs. If the projection still cannot fit, increase the allowance within the hard cap or stop. Never discard write history to make room. A provider can reject an opaque context or discontinue a model. Review the journal and reconcile externally before considering a new task. There is no silent model change or promise of identical model output.

Persistence is off by default. `persist=True` requires a protected signed-in profile. The core writes authenticated encrypted snapshots below the profile's `runs` directory using a fresh nonce and atomic replacement. A save failure blocks further dispatch. Do not copy, edit or restore older snapshots over a live profile. A local attacker with account privileges or a rollback of the whole data directory is outside this guarantee.

Each store holds at most 32 tasks. Expiry is seven days after the last update, enforced on access, inventory and capacity checks. Unresolved actions are exempt so that evidence survives. At capacity, memory may evict the oldest settled terminal task. Durable storage requires explicit cleanup. `clear` only clears chat. Sign-out clears memory runs and notes, leaving encrypted durable tasks for that account. Reconnecting cannot recover removed notes. Delete tasks before signing out if retention is unwanted. Deletion does not erase backups, recipient copies or external changes.

## Sessions in development builds

[Agent Sessions](AGENT-SESSIONS.md) embed the executor journal in a separate versioned record. A turn is outside the standalone run inventory. Use both session and turn IDs to pause, cancel, inspect, resolve or explicitly resume. Verify external effects using the same receipt procedure as for runs.
