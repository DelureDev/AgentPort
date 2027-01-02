# Agent Sessions · development builds

[Protocol 1](PROTOCOL.md) · [SDK capabilities](CAPABILITIES.md) · [Runs](AGENT-RUNS.md) · [Vision](VISION.md) · [Search](WEB-SEARCH.md)

For a single text conversation, keep using `chat`. For an independent tool task, keep using `run`. A session combines the local executor and a history of completed turns. It is separate from authentication (`getSession`) and saved chats. `clear` still clears only the ordinary chat.

## Contract

Use an eligible connected profile. Session IDs are Core-generated UUIDs. Your application chooses a unique `turnId` per command (1–128 ASCII letters, digits, dot, underscore or hyphen). Save it before sending. Initial revision is 0. Read the resulting revision each time. Use one client operation at a time except for inspection, pause and cancellation of the current turn.

| Method | Fields and result |
| --- | --- |
| `createAgentSession` | Required `name`. Optional `model`, `reasoningEffort` with explicit model, `instructions`, `summary`, `allowedTools` and `persist` (default false). Returns the session, including `sessionId`, `revision`, `status`, usage and tool grants. |
| `listAgentSessions` | No fields. Metadata for the connected owner, excluding transcripts, instructions and summaries. |
| `openAgentSession`, `getAgentSession` | Supply `sessionId`. Open also clears the closed flag. Neither generates. A running operation returns a reduced view on inspection. |
| `sendAgentTurn` | Supply `sessionId`, `turnId`, `expectedRevision`, `text`. Optional `observations` (up to 16 selected strings of 64 KiB each), `webSearch` (default off), tool definitions, `toolIdentity` and run budgets. Returns the terminal turn or a known duplicate state. |
| `getAgentTurn` | Supply both IDs to inspect status, usage, calls and any completed answer. Use this after a lost response. |
| `pauseAgentTurn`, `cancelAgentTurn` | Supply both IDs. Acknowledgment can indicate `pausing` or `cancelling`. Inspect the terminal state before issuing more work. |
| `resolveAgentTurn` | Both IDs plus the unknown `callId` and the verified non-null `result`. See [receipt verification](AGENT-RUNS.md#reconcile-a-missing-result). |
| `resumeAgentTurn` | Both IDs, matching tools and identity, optional renewed run budgets. Explicitly continues a paused journal. Never starts another turn. |
| `updateAgentSession` | Supply `sessionId`, `expectedRevision` and at least one of `name`, `instructions`, `allowedTools`, `summary`. Applies only between turns. |
| `closeAgentSession`, `deleteAgentSession` | Supply `sessionId`. Close keeps data for reopen. Delete removes the record. Neither discards a paused or unresolved action. |

The SDKs follow their local naming conventions. See [Python](../sdks/python/README.md), [JavaScript and TypeScript](../sdks/typescript/README.md) and [.NET](../sdks/dotnet/README.md). Local definitions and handlers come from the client registry. Set `toolIdentity` for persistent turns with local tools. Keep this identity stable only while the host implementation and safety contract remain unchanged.

## State, tools and recovery

A new accepted turn or configuration update increments the revision once. Close, reopen, inspection and recovery leave it unchanged. Repeating an accepted ID and payload returns the prior state before comparing revisions. A changed payload (including budgets or tool definitions) returns `turn_conflict`. A new ID with a stale revision returns `revision_conflict`. Use `getAgentTurn` to avoid resubmitting definitions. This protects command admission. An external system still needs receipts or idempotency keys.

The session is idle, running, waiting for approval, paused, awaiting reconciliation or closed. A turn can complete, fail or be cancelled. A cancelled turn can still contain an unknown external effect. Check `recovery` and the calls. Resolve all unknown actions first. A cancelled or completed turn cannot resume. After a crash, inspect the saved session and explicitly decide whether to resume. A resumed model request can consume more quota. No background replay occurs.

Only explicitly listed, currently registered and permitted tools enter a session. Use canonical names like `local.read_status` or `inventory.stock`. Configure `ask` for mutating actions. Registering an approval handler alone does not change an `allow` policy. A prompt, page, screenshot or prior approval cannot extend a grant. Reconfigure trusted MCP servers explicitly after a disconnect. Resume checks the selected model, schemas, endpoint identity, permissions and tool identity before dispatch. Team and Ultra delegation remain independent run features.

Session results use `text`, `model`, `usage`, `warnings`, `requestId`, `sessionId`, `turnId`, `revision`, `status` and the [search metadata](WEB-SEARCH.md). Streaming deltas are provisional. Correlate progress by IDs and sequence. A pending turn may lack an answer or selected model. Request-level errors do not imply that an external action failed. A permission denial never counts as a successful turn. The structured result must fit the 8 MiB transport frame with space for the envelope. An oversized result fails with `message_too_large` before committing a completed answer. Inspect the failed turn for usage and prior actions before explicitly deciding on a new command.

## What survives

Memory sessions are local to the current process and owner. Persistent sessions use separate authenticated, encrypted `agent-sessions-v1` records in the existing protected profile. The profile lock serializes access. One atomic replacement contains the settings, revision, prior journals, active execution, usage and any final answer. The ordinary run inventory and seven-day expiry do not apply. A corrupted record fails closed. Preserve a damaged profile for local investigation and never attach it to a bug report.

Limits are 64 memory and 64 persistent sessions per profile/owner, 2,048 turns each, 16 MiB admission size with room for an active journal, 31 MiB total per snapshot and 128 MiB of serialized in-memory records. A full record returns `session_limit`. Start another session using a confirmed summary when safe. The Core checks room for a full memory snapshot on every start and resume. Before dispatch it reserves space for the largest supported receipt for each simultaneous call, even if projection can deduplicate identical results. A memory checkpoint survives an interrupted operation only while that same Core process stays alive. There is no automatic eviction or hidden summarization. Explicit deletion removes the local record, without guaranteeing erasure from backups.

Only completed turns enter future model context. Cancelled and failed journals remain in the record for recovery evidence. With `autoCompact` the projection removes whole older turns, retaining the current request and keeping function calls paired with outputs. Watch `context_compacted`. This changes the next provider input only. Observations and host-approved summaries are text and may persist. Original image bytes never enter this path automatically. Enable search only when the user agrees to disclose a query based on that context.
