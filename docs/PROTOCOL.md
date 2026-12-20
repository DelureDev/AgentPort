# Local protocol 1

Each SDK spawns one bundled `agentport-core` executable with no arguments, a private stdin pipe and a private stdout pipe. Never bridge these pipes to a webview, TCP listener or remote service. Keep the executable in a trusted directory. Use UTF-8 JSON-RPC 2.0 objects delimited by a single LF. Keep each complete frame at or below 8 MiB including the LF. Read continuously while awaiting a response. Avoid joining stderr to stdout. Never log frames.

## Handshake

The host sends a positive, unique JavaScript-safe integer ID. The core replies with the same ID. Negotiate version 1 before any other call. `appName` and `profile` each require 1–128 UTF-8 bytes, no control characters and no surrounding whitespace. Profile defaults to `default`. Changing either selects a different protected registration.

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocol":1,"appName":"Example","profile":"default"}}
{"jsonrpc":"2.0","id":1,"result":{"protocol":1,"version":"0.3.0","capabilities":{"mcp":true,"memory":true}}}
```

## SDK map

| Protocol / Node | Python | C# | Result |
| --- | --- | --- | --- |
| `getSession` | `get_session` | `GetSessionAsync` | Session |
| `signIn` | `sign_in` | `SignInAsync` | Session after browser consent |
| `signOut` | `sign_out` | `SignOutAsync` | Local sign-out and optional warning |
| `listModels` | `list_models` | `ListModelsAsync` | Ordered array of `slug` and `display_name` |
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

Use object parameters. Commands without options accept `{}`. Both turn methods take nonempty `text` and optional `model`, `instructions` and `timeoutMs` (1–600000, default 120000). Python uses `timeout_ms`. Only `run` accepts `tools`. Without a model, the first visible model is selected. There is one active request. Other commands return `busy` except for a queued sign-out, which also cancels the active operation. Never reuse IDs.

## Streaming and cancellation

```json
{"jsonrpc":"2.0","id":2,"method":"chat","params":{"text":"Hello!"}}
{"jsonrpc":"2.0","method":"text","params":{"requestId":2,"delta":"Hello"}}
{"jsonrpc":"2.0","id":2,"result":"Hello"}
```

Stream deltas are provisional. Treat the final result as authoritative. Do not append the final answer to the same buffer a second time. Discard partial answers on failure. Python's `on_text`, Node's `onText` and .NET's `OnText` deliver text in order. Keep handlers responsive.

Send `{"jsonrpc":"2.0","method":"cancel","params":{"id":2}}` to cancel an active request. The notification has no response ID. An SDK can return local cancellation before the core settles. Token rotation is allowed to finish safely. Cancellation cannot undo a running handler or a submitted request. On shutdown close stdin, drain the pipes and wait for the process. Sign out separately when the user wants to revoke access.

## Host tool requests

A tool definition contains `name`, `description` and a strict object `parameters` schema. Names use 1–64 ASCII letters, digits, underscores or hyphens. The native validator uses Draft 7, blocks schema references and disallows additional object properties. The remote schema subset can be narrower. Start with small, closed schemas. The core validates an entire completed batch before dispatching individual calls. Only registered handlers for that active run may run.

```json
{"jsonrpc":"2.0","id":3,"method":"run","params":{"text":"Read sample.","tools":[{"name":"sample","description":"Read sample","parameters":{"type":"object","properties":{},"required":[]}}]}}
{"jsonrpc":"2.0","id":"tool-b4b2","method":"tool","params":{"requestId":3,"name":"sample","arguments":{},"callId":"call_1","round":1}}
{"jsonrpc":"2.0","id":"tool-b4b2","result":{"value":12}}
{"jsonrpc":"2.0","id":3,"result":"12"}
```

A reverse request uses an opaque string ID. Echo it exactly in either a result or an error. For a failed or declined handler send `{"jsonrpc":"2.0","id":"tool-b4b2","error":{"code":-32000,"message":"tool_failed"}}`. Never include a stack trace or the original exception. Protect against prompt injection inside the application by validating authorization, intended resources and user consent independently.

The core allows 64 definitions, 64 KiB per schema, 4096 bytes per description, 512000 bytes per argument string, four model rounds, 16 unique calls and 1 MiB of cumulative tool results. The final round must complete without further calls. Model request bodies, chat context and individual streams have size limits. Start a new conversation if the history reaches its budget.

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

A reverse `approve` can occur during `callTool` or `run`, including for a `local.name` policy. Only reply `true` for the specific active request and exact action approved by the user. Other values deny. Denied policies are excluded from model definitions. A successful direct call returns the complete MCP result object.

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

See the [troubleshooting table](../FAQ.md#troubleshooting) and [authentication design](AUTH.md).
