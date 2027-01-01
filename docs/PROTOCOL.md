# Local protocol 1

Each SDK spawns one bundled `agentport-core` executable with no arguments, a private stdin pipe and a private stdout pipe. Never bridge these pipes to a webview, TCP listener or remote service. Keep the executable in a trusted directory. Use UTF-8 JSON-RPC 2.0 objects delimited by a single LF. Keep each complete frame at or below 8 MiB including the LF. Read continuously while awaiting a response. Avoid joining stderr to stdout. Never log frames.

## Handshake

The host sends a positive, unique JavaScript-safe integer ID. The core replies with the same ID. Negotiate version 1 before any other call. `appName` and `profile` each require 1–128 UTF-8 bytes, no control characters and no surrounding whitespace. Profile defaults to `default`. Changing either selects a different protected registration.

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocol":1,"appName":"Example","profile":"default"}}
{"jsonrpc":"2.0","id":1,"result":{"protocol":1,"version":"1.0.0-rc.1","capabilities":{"activity":true,"vision":true,"webSearch":true,"agentSessions":true,"agentRuns":true,"agentTeams":true,"agentTeamControls":true,"reasoningEffort":true,"longRuns":true,"ultra":true,"tokenUsage":true,"chatStorage":true,"mcp":true,"memory":true}}}
```

## Negotiated extensions

Negotiate optional features by flag. The example uses a full source build. See [capability decisions](CAPABILITIES.md) and the [SDK and Core matrix](COMPATIBILITY.md). The optional `listModels[].capabilities` keys `text`, `vision`, `tools` and `webSearch` are booleans only when the catalog supplies corresponding metadata. Absence means unknown. A catalog entry does not override account policy. Explicit provider denials can return `vision_unavailable` or `web_search_unavailable`. Existing authentication, permission and rate-limit errors take precedence.

- [inspectImage](VISION.md) uses `vision`. [searchWeb](WEB-SEARCH.md) uses `webSearch`. Both accept isolated inputs only and produce structured results. Neither changes the ordinary chat history. Cancel with the active request ID. The final result or error acknowledges termination.
- Unsupported search options fail with `invalid_params`. Missing completion evidence in required mode yields `search_unconfirmed`. Image validation uses `invalid_image`, `image_too_large` or `image_estimate_unknown`. Provider payloads are never copied into error messages.

### Agent Sessions

`agentSessions` enables [the session lifecycle and turn contract](AGENT-SESSIONS.md#contract). `sendAgentTurn` additionally requires `webSearch` for modes other than off. Session control uses the pair `sessionId` and `turnId`. Standalone run controls cannot target it. Open and inspect never resume execution. Host-generated approvals remain bound to the active request. See [retention and context limits](AGENT-SESSIONS.md#what-survives).

## SDK map

| Protocol / Node | Python | C# | Result |
| --- | --- | --- | --- |
| `getSession` | `get_session` | `GetSessionAsync` | Session |
| `signIn` | `sign_in` | `SignInAsync` | Session after browser consent |
| `signOut` | `sign_out` | `SignOutAsync` | Local sign-out and optional warning |
| `listModels` | `list_models` | `ListModelsAsync` | Ordered list of models and [reasoning levels](#reasoning-effort) |
| `createAgentSession` | `create_agent_session` | `CreateAgentSessionAsync` | New agent conversation |
| `listAgentSessions` | `list_agent_sessions` | `ListAgentSessionsAsync` | Owner-scoped inventory |
| `getAgentSession` | `get_agent_session` | `GetAgentSessionAsync` | Session state |
| `openAgentSession` | `open_agent_session` | `OpenAgentSessionAsync` | Reopened session |
| `updateAgentSession` | `update_agent_session` | `UpdateAgentSessionAsync` | Revised settings |
| `closeAgentSession` | `close_agent_session` | `CloseAgentSessionAsync` | Closed session |
| `deleteAgentSession` | `delete_agent_session` | `DeleteAgentSessionAsync` | Null |
| `sendAgentTurn` | `send_agent_turn` | `SendAgentTurnAsync` | Turn result |
| `getAgentTurn` | `get_agent_turn` | `GetAgentTurnAsync` | Known turn |
| `pauseAgentTurn` | `pause_agent_turn` | `PauseAgentTurnAsync` | Control acknowledgment |
| `resumeAgentTurn` | `resume_agent_turn` | `ResumeAgentTurnAsync` | Explicit continuation |
| `cancelAgentTurn` | `cancel_agent_turn` | `CancelAgentTurnAsync` | Control acknowledgment |
| `resolveAgentTurn` | `resolve_agent_turn` | `ResolveAgentTurnAsync` | Reconciled turn |
| `inspectImage` | `inspect_image` | `InspectImageAsync` | [One-shot observation](VISION.md) |
| `searchWeb` | `search_web` | `SearchWebAsync` | [Search results](WEB-SEARCH.md) |
| `chat` | `chat` | `ChatAsync` | Full answer, retaining completed turns |
| `run` | `run` | `RunAsync` | Standalone answer, with optional tools |
| `clear` | `clear` | `ClearAsync` | Null, clears chat history |
| `resumeAfterLimit` | `resume_after_limit` | `ResumeAfterLimitAsync` | Null, releases the generation pause |
| `registerTool` | `register_tool` | `RegisterTool` | Local handler registration, no RPC |
| `configure` | `configure` | `ConfigureAsync` | Replace the configuration and return provider and MCP catalog |
| `configureFile` | `configure_file` | `ConfigureFileAsync` | SDK helper reads trusted JSON and calls `configure` |
| `listTools` | `list_tools` | `ListToolsAsync` | MCP tools, including denied entries |
| `callTool` | `call_tool` | `CallToolAsync` | Direct MCP result object |
| `onApproval` | `on_approval` | `OnApproval` | Local callback for reverse `approve` requests |
| `remember` | `remember` | `RememberAsync` | Save or overwrite one string |
| `recall` | `recall` | `RecallAsync` | String or null for a missing key |
| `forget` | `forget` | `ForgetAsync` | Delete one key if present |
| `close` | `close` | `CloseAsync` | Releases the child process, no RPC |

No tool, token or URL appears in the session object. `state` is `signed-out`, `connected`, `signed-in-no-plan` or `reauth-required`. Optional `email` is private. Display any `warning`. An existing grant can be refreshed on use.

Use object parameters. Commands without options accept `{}`. Both turn methods take nonempty `text` and optional `model`, `instructions` and `timeoutMs` (1–86400000, default 120000). Both also accept `modelTimeoutMs` to cap one model response within that deadline. Python uses `timeout_ms` and `model_timeout_ms`. Of the two turn methods, only `run` accepts `tools`. Resume also receives the current tool snapshot. Without a model, the first visible model is selected. There is one active request. Other commands return `busy` except for [active run controls](#agent-runs) and a queued sign-out, which also cancels the active operation. Never reuse IDs.

## Usage and saved chats

Protocol 1 adds `tokenUsage` and `chatStorage` in 0.7.0. The [wire fields, ranges, warnings and retention rules](USAGE.md) apply to all SDKs. Send the optional `maxTokens`, `contextWindowTokens` and `autoCompact` directly on `chat`, `run` or `resumeRun`. Do not send null. Omit an option on resume to inherit its prior value.

| Method | Parameters | Result |
| --- | --- | --- |
| `getUsage` | `{}` | Last report with `byModel` or null |
| `saveChat` | `{"chatId":"design-1"}` | null |
| `restoreChat` | `{"chatId":"design-1"}` | null |
| `deleteChat` | `{"chatId":"design-1"}` | null |
| `listChats` | `{}` | Array of `{chatId,updatedAtMs,turns}` |

A completed turn still returns a string. `model.started` includes estimated context. The `usage.updated` run event contains a `usage` report without the per-specialist array. `getRun` includes a full `usage` report and `listRuns` includes summaries. The data contains no prompts, outputs or pricing.

## Reasoning effort

Check `initialize.result.capabilities.reasoningEffort` before sending an explicit level. A missing or false flag means the SDK can still use the default mode. If a level was requested, fail locally with `unsupported_reasoning_effort` before sending the turn. This flag describes the core. Each model and profile has its own choices.

```json
{"jsonrpc":"2.0","id":2,"method":"listModels","params":{}}
{"jsonrpc":"2.0","id":2,"result":[{"slug":"demo-a","display_name":"Demo A","reasoningEfforts":["low","medium","high"],"defaultReasoningEffort":"medium"},{"slug":"demo-b","display_name":"Demo B","reasoningEfforts":[]}]}
{"jsonrpc":"2.0","id":3,"method":"run","params":{"model":"demo-a","reasoningEffort":"high","text":"Compare options"}}
{"jsonrpc":"2.0","id":4,"method":"chat","params":{"model":"demo-b","text":"Give a short answer"}}
```

The example names are illustrative. Keep the order returned by `listModels`. The [profile catalog](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) supplies per-model presets. The adapter reads `supported_reasoning_levels[].effort` in order and removes duplicates, invalid tokens and the reserved string `auto`. An absent or empty `reasoningEfforts` means no selectable levels. The optional `defaultReasoningEffort` is reported only when `default_reasoning_level` matches an advertised level. Never infer a level from the model name or from another account. Refresh the picker after switching profiles.

| Input | Result |
| --- | --- |
| Neither option | First visible model, provider chooses effort |
| `model` alone | Explicit model, provider chooses effort |
| `model` and `reasoningEffort` | Exact, case-sensitive selection for every model request in the turn |
| Effort alone or a non-string effort, including JSON null | `invalid_params` |
| Unavailable explicit model | `model_unavailable` |
| Level outside the model's list, including `auto` | `unsupported_reasoning_effort` |

Use `reasoning_effort` in Python and `reasoningEffort` in Node and .NET. Omit the option for automatic mode. A follow-up `chat` without a level starts with provider defaults even when the previous turn used a level. For ordinary explicit levels the core adds `reasoning.effort` to the [Responses request](https://developers.openai.com/api/docs/guides/reasoning) on every round, including the final response. With no effort it leaves the request shape unchanged. A higher level may consume more time and plan allowance.

### Ultra

Check `capabilities.ultra` and choose a model whose current `reasoningEfforts` includes `ultra`. The adapter exposes Ultra only if the catalog advertises both `ultra` and `max`. It excludes `persistent`. A request for an unavailable preset fails with `unsupported_reasoning_effort`. Local checkpoint storage (`persist`) remains independent of reasoning effort.

Explicit Ultra uses `max` on the selected model and makes `local.agentport_delegate` available to the coordinator. AgentPort schedules these calls in the local core using the [supported tool interface](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations). Inference still goes to OpenAI. Each specialist receives its own task, which may contain context the coordinator included. The core attaches no host tools, MCP tools, prior history or private notes to that request. Specialists cannot delegate again. Only the coordinator can ask the host to act, subject to existing approvals. A registered tool with this reserved name fails with `duplicate` in an Ultra run.

The model decides whether to delegate. Each specialist costs one additional generation request and one call from the same budget. At most two specialists run concurrently. Their results go back to the coordinator. The core streams coordinator text only. In addition to tool events, watch for `agent.started`, `agent.completed` and `agent.failed`. Explicit resume can retry a missing specialist answer and charge again. It cannot replay an unresolved host action.

The core checks the current profile catalog before inference and again on resume. It returns stable errors in `error.data.code` and never retries a refused generation at a different effort. A failure to fetch the catalog is reported as a provider or connection error. `model.started`, `getRun` and `listRuns` include `reasoningEffort` only for explicit choices. They expose no private reasoning. An older checkpoint has no selected effort. If access changes while paused, restore access before resuming or start a new task. Resume rejects overrides of both fields and cannot execute pending tools after a failed access check.

## Bounds for structured results

For `inspectImage`, `searchWeb` and session answers, reserve 128 bytes of the frame limit for the RPC envelope and final metadata changes. A larger result returns `message_too_large`. Accepted session turns retain a queryable failure and usage instead of committing an answer the client cannot retrieve. A full record or insufficient room to journal a pending group returns `session_limit`. Resolve earlier uncertain actions before starting more work.

## Agent teams

Protocol 1 adds `capabilities.agentTeams` in 0.8.0. When a host requests `team` without this capability, the SDK rejects the request locally with `unsupported_agent_teams`. The [schema, examples and validation rules](TEAMS.md) apply to all SDKs. Send the object on `run` only. Explicit null, unknown fields, a team on `chat` or `resumeRun`, and an Ultra coordinator with a team are invalid.

```json
{"jsonrpc":"2.0","id":2,"method":"run","params":{"text":"Compare both plans","team":{"stages":[[{"name":"cost","instructions":"Compare costs."},{"name":"risk","instructions":"List risks."}],[{"name":"review","instructions":"Check both analyses."}]]}}}
```

Protocol 1 adds `capabilities.agentTeamControls` in 0.8.1. Send `team.maxDepth`, `team.maxRepeatedCalls`, member `tools` and member `budget` only with this capability. Otherwise the SDK returns `unsupported_team_controls`. Omit the controls to use a basic team on 0.8.0. [Limits and defaults](TEAMS.md#budgets-and-repeat-limits)

The core validates all pending model selections against one profile catalog before any member runs. A stage admits its outstanding requests together. Stage numbers start at 1. Before coordinator round 1, each attempt emits `agent.started` and an `agent.tools_requested`, `agent.completed` or `agent.failed` outcome when observed. These events carry `name`, `stage`, `callId`, `state`, `model`, an optional `reasoningEffort` and an optional safe error. IDs are stable within the run across retries. The core reserves these IDs against member and coordinator tool collisions. Member text never appears in a delta or event field. The coordinator can quote it.

`getRun.team.stages` mirrors the declared order with that metadata, `tools`, `budget` and nullable `output`. The budget reports the configured limits plus `modelCallsUsed`, `toolCallsUsed`, `toolRoundsUsed`, `resultBytes` and nullable `tokensUsed` for this segment. Member state progresses from `planned` to `sent` to `completed`. A missing output can return to `planned` with an error. Check the overall run status and `resumable` before attempting recovery. `listRuns` omits member outputs. `usage.specialists` carries a per-member count, including retries. The coordinator still returns a single string.

For a team with any tool grants, the core sends a reverse `approve` request for **every** action. The actor is the member named in `agent` or the coordinator when the field is absent. A member’s tool `callId` is distinct from its member ID. Member actions include `agent` in tool events, local `tool` callbacks and journal entries. Members receive only the schemas granted to them. A report cannot authorize a coordinator action.

```json
{"jsonrpc":"2.0","id":"approve-123","method":"approve","params":{"requestId":2,"agent":"reader","callId":"lookup_1","server":"inventory","name":"inventory.stock","arguments":{"item":"pencil"},"provider":"chatgpt"}}
```

A dispatched member action with no trustworthy receipt is `unknown`. Inspect the actor and verify the external outcome before `resolveRun`. A non-null result goes into the originating transcript. Resolution cannot undo cancellation. See [team recovery](TEAMS.md#inspect-and-recover).

## Streaming and cancellation

```json
{"jsonrpc":"2.0","id":2,"method":"chat","params":{"text":"Hello!"}}
{"jsonrpc":"2.0","method":"text","params":{"requestId":2,"delta":"Hello"}}
{"jsonrpc":"2.0","id":2,"result":"Hello"}
```

Stream deltas are provisional. Treat the final result as authoritative. Do not append the final answer to the same buffer a second time. Discard partial answers on failure. Python's `on_text`, Node's `onText` and .NET's `OnText` deliver text in order. Keep handlers responsive.

Send `{"jsonrpc":"2.0","method":"cancel","params":{"id":2}}` to cancel an active request. The notification has no response ID. An SDK can return local cancellation before the core settles. Token rotation is allowed to finish safely. Cancellation cannot undo a running handler or a submitted request. On shutdown close stdin, drain the pipes and wait for the process. Sign out separately when the user wants to revoke access.

### Check whether the Core is free

An initialized Core advertising `capabilities.activity` accepts `getActivity` with no parameters even while another request is waiting for approval, running or cancelling. The method reads only the state of this pipe. It never refreshes credentials, sends a provider request, lists tools or changes a journal.

```json
{"jsonrpc":"2.0","id":3,"method":"getActivity","params":{}}
{"jsonrpc":"2.0","id":3,"result":{"status":"cancelling","requestId":2}}
{"jsonrpc":"2.0","id":2,"error":{"code":-32000,"message":"cancelled","data":{"code":"cancelled"}}}
{"jsonrpc":"2.0","id":4,"method":"getActivity","params":{}}
{"jsonrpc":"2.0","id":4,"result":{"status":"idle"}}
```

- `busy` identifies the active request. `cancelling` means its cancellation token is set. Both carry `requestId`. If the operation finishes promptly, the next observation can already be `idle`.
- `idle` means the Core has emitted its previous terminal reply and has no current operation. This snapshot does not reserve the client. Serialize submissions in the host and handle a competing `busy` response. Do not send further work during sign-out.
- An SDK can return early on local cancellation. Stop rendering, invalidate that view's callbacks, and check `get_activity()` in Python, `getActivity()` in Node or `GetActivityAsync()` in .NET using a fresh timeout. Poll with a short delay and a deadline. The SDK reports `unsupported_activity` on an older Core. Avoid an automatic retry or a sign-out to test readiness.
- An already running host handler can outlive the Core request. Inspect a saved turn or run, reconcile external receipts and wait for application-owned callbacks as needed. An idle snapshot cannot confirm that a provider cancelled its work, undo a write or establish final usage. A transport failure leaves the outcome unknown.

## Host tool requests

A tool definition contains `name`, `description` and a strict object `parameters` schema. Names use 1–64 ASCII letters, digits, underscores or hyphens. The native validator uses Draft 7, blocks schema references and disallows additional object properties. The remote schema subset can be narrower. Start with small, closed schemas. The core validates an entire completed batch before dispatching individual calls. Only registered handlers for that active run may run.

```json
{"jsonrpc":"2.0","id":3,"method":"run","params":{"text":"Read sample.","tools":[{"name":"sample","description":"Read sample","parameters":{"type":"object","properties":{},"required":[]}}]}}
{"jsonrpc":"2.0","id":"tool-b4b2","method":"tool","params":{"requestId":3,"name":"sample","arguments":{},"callId":"call_1","round":1}}
{"jsonrpc":"2.0","id":"tool-b4b2","result":{"value":12}}
{"jsonrpc":"2.0","id":3,"result":"12"}
```

A reverse request uses an opaque string ID. Echo it exactly in either a result or an error. For a failed or declined handler send `{"jsonrpc":"2.0","id":"tool-b4b2","error":{"code":-32000,"message":"tool_failed"}}`. Never include a stack trace or the original exception. Protect against prompt injection inside the application by validating authorization, intended resources and user consent independently.

The core allows 64 definitions, 64 KiB per schema, 4096 bytes per description and 512000 bytes per argument string. The defaults are four model rounds, 16 unique calls and 1 MiB of cumulative tool results. The final round must complete without further calls. AgentPort 0.4.0 and later support [per-run limits](#agent-runs). Model request bodies, chat context and individual streams have size limits. Start a new conversation if the history reaches its budget.

## MCP tools and approvals

Check initialization capabilities before using optional features. Missing flags indicate an older core. The full runtime provides both features. Read [configuration and policies](MCP.md) before calling `configure`. A replacement must include all policies you want to keep. File reading is a host SDK operation.

```json
{"jsonrpc":"2.0","id":5,"method":"configure","params":{"mcpServers":{"catalog":{"url":"https://example.invalid/mcp"}},"permissions":{"catalog.search":"ask"}}}
{"jsonrpc":"2.0","id":6,"method":"listTools","params":{}}
{"jsonrpc":"2.0","id":7,"method":"callTool","params":{"name":"catalog.search","arguments":{"q":"pencil"}}}
{"jsonrpc":"2.0","id":"approve-123","method":"approve","params":{"requestId":7,"server":"catalog","name":"catalog.search","provider":"chatgpt","arguments":{"q":"pencil"}}}
{"jsonrpc":"2.0","id":"approve-123","result":false}
{"jsonrpc":"2.0","id":7,"error":{"code":-32000,"message":"permission_denied","data":{"code":"permission_denied"}}}
```

The example omits discovery replies. Each catalog entry contains `server`, `tool`, `name`, `description`, `parameters` and `permission`. Use the exact full name returned. Server IDs use 1–32 ASCII letters, digits, underscores or hyphens. `local` is reserved. Discovered names may also contain periods and have a 128-byte maximum. The core maps full names to provider-compatible function aliases and routes calls to the original connection.

MCP schemas use JSON Schema 2020-12 by default and accept an explicit Draft 7 declaration. Optional properties are allowed. The local validator closes object schemas, rejects explicit open objects and blocks references and unsupported dialect declarations. Registered host functions retain strict Draft 7 validation. A task can advertise up to 64 definitions.

A reverse `approve` can occur during `callTool`, `run` or `resumeRun`, including for a `local.name` policy. Only reply `true` for the specific active request and exact action approved by the user. Other values deny. Denied policies are excluded from model definitions. A successful direct call returns the complete MCP result object.

## Profile notes

```json
{"jsonrpc":"2.0","id":8,"method":"configure","params":{"memory":true}}
{"jsonrpc":"2.0","id":9,"method":"remember","params":{"key":"units","value":"Use metric units."}}
{"jsonrpc":"2.0","id":10,"method":"recall","params":{"key":"units"}}
{"jsonrpc":"2.0","id":11,"method":"chat","params":{"text":"Suggest a distance.","memoryKeys":["units"]}}
{"jsonrpc":"2.0","id":12,"method":"forget","params":{"key":"units"}}
```

Both `chat` and `run` accept `memoryKeys` (`memory_keys` in Python). Selected values are inserted as untrusted user context for the current model request and follow-up rounds of the task. This extra message is excluded from retained chat history. Model answers may still repeat the values. The SDK never selects keys implicitly.

## Failures

Standard JSON-RPC error numbers cover parsing, invalid requests, missing methods and invalid parameters. Service and runtime failures use `-32000`. The stable code is in `error.data.code` and the raw protocol may include an HTTP status. Do not parse text to infer account or plan information.

```json
{"jsonrpc":"2.0","id":4,"error":{"code":-32000,"message":"reauth_required","data":{"code":"reauth_required"}}}
```

See the [troubleshooting table](FAQ.md#troubleshooting) and [authentication design](AUTH.md).

## Agent runs

AgentPort 0.4.0 introduced this extension. Send `agentEvents: true` in `initialize.params` to receive `event` notifications. Check `result.capabilities.agentRuns` before using new methods. The core stays on protocol 1 and suppresses these notifications for older clients. See the [run and recovery guide](AGENT-RUNS.md) for safety requirements.

| Wire method | Python | Node | .NET | Parameters |
| --- | --- | --- | --- | --- |
| `run` | `run` | `run` | `RunAsync` | Existing fields plus optional budgets, `persist`, `compact` and `toolIdentity` |
| `pauseRun` | `pause` | `pause` | `PauseAsync` | `runId` |
| `resumeRun` | `resume` | `resume` | `ResumeAsync` | `runId`, current `tools`, optional budgets, `compact` and same `toolIdentity` |
| `cancelRun` | `cancel` | `cancel` | `CancelAsync` | `runId` |
| `getRun` | `get_run` | `getRun` | `GetRunAsync` | `runId` |
| `listRuns` | `list_runs` | `listRuns` | `ListRunsAsync` | Empty object |
| `deleteRun` | `delete_run` | `deleteRun` | `DeleteRunAsync` | `runId` |
| `resolveRun` | `resolve_run` | `resolveRun` | `ResolveRunAsync` | `runId`, `callId` and host-verified non-null JSON `result` |
| `event` | `on_event` | `onEvent` | `OnEvent` | Notification, no reply |

Run and resume return a string. SDKs snapshot registered tools for each request. Resume never accepts new text, model, reasoning effort, instructions, memory keys or persistence mode. Tools require their original definitions and effective permissions. `toolIdentity` is an optional nonempty host version or target identifier up to 256 bytes. Persistent inline tools require it. `persist` and `compact` are booleans, initially false. The core rejects unknown options and enforces integer limits before dispatch.

| Wire field | Python | Default | Inclusive range |
| --- | --- | ---: | --- |
| `maxToolRounds` | `max_tool_rounds` | 3 | 1–512 |
| `maxToolCalls` | `max_tool_calls` | 16 | 1–512 |
| `timeoutMs` | `timeout_ms` | 120000 | 1–86400000 |
| `modelTimeoutMs` | `model_timeout_ms` | Remaining segment time | 1–86400000 |
| `maxStagnantRounds` | `max_stagnant_rounds` | 3 | 0–512 |
| `maxContextBytes` | `max_context_bytes` | 8388608 | 1–8388608 |
| `maxToolResultBytes` | `max_tool_result_bytes` | 1048576 | 1–1048576 |

Time, rounds and calls are per segment. Context covers the entire serialized model body including schemas, instructions and selected notes. The result budget covers aggregate encoded outputs in the selected projection. Each model stream remains bounded at 8 MiB. `chat` accepts the two timeout options. Check `capabilities.longRuns` for extended budgets, per-request timeouts and loop detection. The earlier limits were 20 rounds, 64 calls and 600000 ms. The smaller of the remaining segment time and `modelTimeoutMs` applies to each coordinator or specialist request. These settings do not extend individual MCP transport limits.

The budget reports `modelTimeoutMs`, `maxStagnantRounds` and `stagnantRounds`. The counter tracks consecutive batches with identical tool names, arguments and results, ignoring provider call IDs and order. The coordinator can still answer or change actions. At the threshold the core pauses before dispatching the same actions again. Zero disables this safeguard. An explicit resume resets the counter.

`getRun` returns `runId`, `model`, optional `reasoningEffort`, `status`, `round`, `persist`, `reason`, `resumable`, `recovery`, `startedAtMs`, `updatedAtMs`, `budget`, `calls` and `answer`. `listRuns` returns summaries without calls or answers. Deletion returns null. A call records `callId`, optional `agent`, qualified `name`, `server`, `round`, `ask`, `hints`, `state`, timestamps, optional error and `resolved`. The states are `planned`, `awaiting_approval`, `approved`, `sent`, `completed`, `failed`, `denied` and `unknown`. An unknown entry can include its sensitive `operationKey`. Resolution returns the updated state. The original task, raw arguments and full transcript stay private to the core.

During execution only matching `getRun`, `pauseRun` and `cancelRun` control requests and queued sign-out can interrupt normal serialization. Use a fresh numeric request ID per control. Active control replies acknowledge `pausing` or `cancelling`. The original request reports the actual outcome. Cancelling an idle paused task returns its updated state. The existing `cancel` notification still addresses the numeric request ID. The OS profile lock excludes a second core across all runs in that profile.

### Event stream

```json
{"jsonrpc":"2.0","method":"event","params":{"requestId":8,"runId":"b27ec8bd-9aff-4209-9364-322d52fb7fa5","seq":7,"type":"tool.started","round":1,"server":"stock","name":"stock.lookup","callId":"call_a","description":"stock.lookup","state":"sent","status":"running","startedAtMs":1700000000000,"timestampMs":1700000000100,"toolStartedAtMs":1700000000100,"durationMs":0,"budget":{"roundsUsed":1,"roundsRemaining":2,"callsUsed":1,"callsRemaining":15,"totalCalls":1,"contextBytes":987,"contextRemaining":8387621,"resultBytes":0,"resultRemaining":1048576,"timeoutMs":120000}}}
```

- A segment begins with `run.started` or `run.resumed`. A model request emits `round.started`, `model.started` and zero or more `model.text_delta` events with `delta`. The existing `text` notification remains independent.
- `tool.requested` follows full batch validation. `tool.approval_required` precedes a reverse approval. `tool.approved` includes policy grants. `tool.denied` ends a refused action. `tool.started` marks a committed dispatch intent, without proving delivery. `tool.completed` and `tool.failed` describe observed outcomes. `round.completed` closes a finished round.
- A segment ends with `run.completed`, `run.cancelled`, `run.paused` or `run.failed`. Check the structured `error` and call states. Admission failures before a segment starts can return only an RPC error. A broken pipe can prevent delivery.
- `runId` is a UUID spanning segments. `requestId` changes on resume. `seq` increases per task. Gaps are possible after a crash. There is no event replay. Use `getRun` to rebuild current state. Round zero precedes the first model request. Times are Unix milliseconds. Duration measures elapsed wall time from task start, or from dispatch for started tool entries. The budget reports the last model body, raw result bytes, per-segment usage and total dispatch attempts. Compaction may reduce the transmitted result size below the raw count.

### Programmatic recovery

Read `error.data.code` and the more specific `reason`, `resumable`, `recovery` and `runId`. HTTP errors may carry a numeric `status`. Python and Node expose `error.data`. C# exposes `ErrorData`. Query the journal after any ambiguous failure. Only `paused` with `resumable: true` is eligible for resume. The other statuses are `running`, `completed`, `failed`, `cancelled` and `needs_resolution`.

| Reason or admission code | Typical next action |
| --- | --- |
| `round_limit`, `call_limit` | Existing `budget` code. Authorize a fresh segment with enough capacity for the pending batch. |
| `context_limit`, `result_limit` | Existing `budget` code. Raise the allowance or enable duplicate compaction when possible. |
| `no_progress` | `budget` with `review_progress`. Review repeated results before resuming the pending batch. |
| `model_timeout` | One model request hit its own limit. Inspect the run and adjust `modelTimeoutMs` on explicit resume if needed. |
| `paused`, `timeout`, `temporary` | Review the journal and resume explicitly when eligible. |
| `limit` | Provider allowance exhausted. Wait and explicitly release the generation pause. |
| `connection_lost`, `tool_unavailable` | Check account and target. Reconfigure broken transports, then recheck eligibility. |
| `cancelled` | Terminal. Inspect any unresolved effects. |
| `outcome_unknown`, `verify_operation` recovery | Block generation. Verify the destination and reconcile each unknown call. |
| `tools_changed`, `memory_changed`, `memory_missing` | Restore trusted original bindings or leave stopped. A rejected resume preserves the previous checkpoint. |
| `context_unavailable`, `history_limit`, `duplicate_operation` | Review prior changes. Exact replay is unavailable or unsafe. |
| `profile_locked`, `busy` | Use the owning client or wait for release. |
| `run_history_full`, `run_expired`, `run_not_found` | Review retention and application/profile selection. |
| `run_storage_unavailable`, `run_storage` | Check protected storage and inspect the last readable checkpoint. Never infer that a failed save prevented a remote change. |

`configure` also accepts `parallelTools` and `operationKeys`. See [policy and concurrency](MCP.md#agent-call-policies).
