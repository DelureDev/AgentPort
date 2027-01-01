# AgentPort Python SDK

Python 3.10+; no runtime dependencies. Install the wheel matching your platform.

The 1.0 release candidate adds vision, web search and agent sessions.
Use a [local build](https://github.com/DelureDev/AgentPort/blob/main/docs/LOCAL-BUILD.md)
or a [verified archive](https://github.com/DelureDev/AgentPort/blob/main/docs/SIGNING.md)
from an official GitHub release. Stable 0.8.1 supports chat and runs.
No registry package has been published.
For a no-account alternative, run the [offline inventory example](https://github.com/DelureDev/AgentPort/tree/main/examples#readme).

Run the terminal example below only with an SDK built for your platform. Connecting
opens OpenAI in your browser and grants the local app identity and ongoing access.
The model request sends `Hello!` to OpenAI, uses your plan allowance and may spend
extra credits if enabled. Review [usage settings](https://chatgpt.com/settings/usage),
[data and privacy](https://github.com/DelureDev/AgentPort/blob/main/docs/FAQ.md#what-leaves-my-computer)
and [revocation](https://github.com/DelureDev/AgentPort/blob/main/SECURITY.md#disconnect-and-recover)
before consenting. Never paste passwords, codes, tokens or callback URLs into this
example. Closing a client leaves the session active. Use the SDK sign-out method or disconnect
in ChatGPT settings. Host apps must supply their own privacy notice.

```python
import asyncio
import sys
from agentport import AgentPort

def consent(prompt):
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        return False
    try:
        return input(prompt + ' [y/N] ').strip().lower() == 'y'
    except (EOFError, KeyboardInterrupt):
        return False

async def main():
    async with AgentPort('My App') as client:
        session = await client.get_session()
        if session.get('warning'):
            print(session['warning'])
        if session['state'] != 'connected':
            if not consent('Connect in your browser and grant ongoing access to your ChatGPT plan?'):
                return
            session = await client.sign_in()
            if session.get('warning'):
                print(session['warning'])
        if session['state'] != 'connected':
            print('Not connected:', session['state'])
            return
        if consent('Send Hello! to OpenAI using plan allowance and possible extra credits?'):
            print(await client.chat('Hello!'))

asyncio.run(main())
```

Methods: `get_session`, `list_models`, `chat`, `clear`, `register_tool`, `run`,
`on_text`, `resume_after_limit`, `sign_out`, `close`. Conversations accept optional
`model`, `instructions`, `timeout_ms`. Cancel the awaiting asyncio task to cancel
the core request. Text handlers receive each delta. Tool handlers receive an
arguments dictionary and return JSON values; synchronous and async handlers work.

For an already connected user, after consent to model use and any tool actions:

```python
client.register_tool('lookup', 'Look up an item',
    {'type': 'object', 'properties': {'id': {'type': 'string'}}, 'required': ['id']},
    lambda arguments: {'name': 'Example'})
client.on_text(lambda delta: print(delta, end=''))
await client.run('Look up item 1')
```

Build: `py -3.13 sdks/python/build_wheel.py --binary PATH --output DIST --target TARGET`.
Targets: `win_amd64`, `macosx_11_0_arm64`, `manylinux_2_35_x86_64`,
`manylinux_2_35_aarch64`. Supply the actual release core for each target; the
builder never cross-compiles or downloads code. Wheel files preserve Unix execute
permissions. Test: `py -3.13 -m unittest discover -s sdks/python/tests -v`.

Optional release notices: add `--notices PATH/THIRD_PARTY_NOTICES.md` to the
wheel builder. Wheels include MIT metadata, the MIT license and supplied notices
under `.dist-info/licenses/` with their RECORD hashes.

## Configuration, external tools and memory

For a complete offline MCP example with a sample server, refusal and
host-approved execution, see [the inventory examples](https://github.com/DelureDev/AgentPort/tree/main/examples).
These examples use installed artifacts and require no sign-in, model requests or memory writes.

For a connected chat, use the sign-in flow at the top of this README before
calling chat/run. Configuration alone does not authenticate a session.

See the [MCP guide](https://github.com/DelureDev/AgentPort/blob/main/docs/MCP.md)
for trusted server configuration and permissions.

Use `await client.configure_file("agentport.json")` to explicitly load trusted JSON.
Cancel an asyncio task to cancel its active request; `call_tool` also accepts `timeout_ms`.

Configuration replaces the entire previous configuration. Omitted values default to ChatGPT,
no memory, and `ask` permission for MCP tools. `mcpServers` maps server IDs to
`{ "command": "/absolute/path/to/trusted-server", "args": [] }` or
`{ "url": "https://example.invalid/mcp", "tokenEnv": "AGENTPORT_MCP_SAMPLE" }`.
`permissions` maps `server.tool` or `local.tool` names to `ask`, `allow`, or `deny`.
Only configure trusted servers. Config file helpers have an 8 MiB read limit and never run implicitly.

Tool listings include `name`, `server`, `tool`, `description`, `parameters`, and `permission`.
Pass the returned `server.tool` name to the tool-call API. Results may be any JSON value.
Memory values are strings; recall returns a string or null. Only explicitly supplied memory keys
are included in conversations.

Approval callbacks receive `requestId`, `server`, `name`, `arguments`, and `provider`.
Only an explicit boolean true approves; missing handlers and exceptions deny. Handlers are
snapshotted for each run or tool call, and a late answer after completion or cancellation cannot approve.

### Long-running agent tasks

Each execution segment accepts `maxToolRounds` (1–512), `maxToolCalls`
(1–512), `maxContextBytes` (1–8388608), `maxToolResultBytes` (1–1048576,
aggregate), and `timeoutMs` (1–86400000). Python uses snake_case names.
The core validates budgets and reserves a final model answer round.
`persist` defaults to false. Opt in to durable checkpoints. `compact` defaults
to false and enables deterministic context compaction without paid model calls.
`toolIdentity` is required for persistent inline tools. Use a stable version
that changes with the handler or its target. Supply it again on resume. For
MCP, use the same option to bind a tenant or external configuration revision.

Progress events are JSON objects containing `requestId`, `runId`, `seq`, `type`,
round/timing/status/budget fields and optional tool/error fields. Events describe
observed actions, exclude tool arguments/results by default, and preserve wire
order. Keep callbacks short. Python and TypeScript accept async callbacks.
Existing text and approval callbacks remain available. Initialization advertises
`agentEvents: true`; protocol 1 and older cores remain supported for existing APIs.

After a cooperative pause the original run fails with `paused` and structured recovery
data after its checkpoint. Resume supplies the current registered inline-tool
snapshot and revalidates the core's saved tools/permissions. Resume accepts budget,
timeout, compact and tool identity options, but no memory keys. Cancellation tokens
or AbortSignal still cancel an individual RPC. The core owns run/resume deadlines.
Lifecycle methods return JSON metadata. List returns an array. Run and resume return text.
Do not automatically retry unknown mutating outcomes. `resolveRun` accepts a result
as a host attestation. Verify the external receipt first. The core does not
execute or retry that operation. There is no general exactly-once guarantee.
The examples show separate commands for different run states. Never chain them
automatically. Resume renews rounds, calls and time. Context and accumulated
results stay bounded across resumes. Keep the same configuration, permissions
and current tool registrations. Only after a provider limit, release the
generation pause with the existing resume-after-limit method before resuming.

```python
client.on_event(lambda event: print(event['seq'], event['type']))
try:
    answer = await client.run('Complete the task', max_tool_rounds=20,
                              max_tool_calls=64, timeout_ms=600000, persist=True)
except AgentPortError as error:
    print(error.code, error.data)  # runId, reason, resumable, recovery, status if present

# Use the runId from an event or structured error:
await client.pause(run_id)
answer = await client.resume(run_id, max_tool_rounds=20, timeout_ms=600000)
await client.cancel(run_id)
state = await client.get_run(run_id)
history = await client.list_runs()
await client.resolve_run(run_id, call_id, verified_result)
await client.delete_run(run_id)
```

### Reasoning effort

```python
models = await client.list_models()
# Choose an actual model and level advertised for this profile.
model = next((m for m in models if m.get('reasoningEfforts')), None)
if model:
    level = model['reasoningEfforts'][0]
    await client.chat('Compare options', model=model['slug'], reasoning_effort=level)
    await client.run('Compare options', model=model['slug'], reasoning_effort=level)
await client.chat('Continue')  # automatic model and provider effort
```

Omitting the level uses provider defaults for that turn. A level requires an explicit model. Missing `reasoningEfforts` means an empty list. `defaultReasoningEffort`, when supplied, is informational. Explicit effort on an older core fails locally with `unsupported_reasoning_effort`. Resume preserves the saved model and effort and accepts no overrides.

### Ultra and longer runs

Choose an explicit model that lists `ultra` and set `reasoning_effort="ultra"`.
The coordinator can delegate independent tasks to two specialists at a time.
AgentPort uses the same model at `max` for all three. Each specialist receives
the assigned task without tools and uses one call and extra plan allowance.

Start and resume accept up to 512 tool rounds and 512 calls. The defaults
remain 3 rounds, 16 calls and 120 seconds. Set `timeout_ms` to allow up to
24 hours. Use `model_timeout_ms` to cap each response within the remaining time.
By default the core pauses before repeating the same actions after three
identical batches and results. Review `no_progress` before resuming.
Set `max_stagnant_rounds` from 1 to 512 or use 0 for intentional polling.

Ultra and extended limits require matching core capabilities. The SDK rejects
unsupported requests locally. Persistent reasoning is deferred. Checkpoint
storage remains available with `persist` and a stable `tool_identity` for
inline tools. Resume retains the original model and effort.

### Token usage and saved chats (0.7.0)

Chat, run and resume accept `max_tokens`, `context_window_tokens` and `auto_compact`. Use `get_usage()` to inspect consumption. Manage snapshots with `save_chat(chat_id)`, `restore_chat(chat_id)`, `delete_chat(chat_id)`, `list_chats()`. Token budgets cover total input + output per segment (1..1,000,000,000), reset on resume, and block the next request boundary. An in-flight response can exceed the threshold. They do not set provider `max_output_tokens`. Context overrides accept 256..100,000,000 tokens. Automatic compaction is opt-in (default off) and deterministic, without extra inference.

Usage returns the last turn or segment report, or null. Report fields include model/runId, totals, coordinator, optional specialists, segment, maxTokens/remainingTokens, context estimate/window/percent/source, compactions and warning codes. Counts include requests/reportedRequests, input/output/totalTokens and nullable cachedInputTokens (already included in input). Unreported requests are excluded from token figures. Run totals accumulate across resumes. The getRun and listRuns methods expose optional usage, and runs emit `usage.updated`. getUsage additionally includes optional byModel process/session totals. Context percent is approximate. Unknown windows produce null.

Saved chat IDs contain 1..64 ASCII letters, digits, underscores or hyphens. Explicit saves are encrypted and private to the account/profile. Saving overwrites, restoring replaces active chat, and clear only clears memory. Save/restore/delete return null. Listing returns `{chatId, updatedAtMs, turns}` entries. Older cores reject token features locally with `unsupported_token_usage` and saved chats with `unsupported_chat_storage`. Protocol 1 and existing text returns are unchanged.

### Custom agent teams (0.8.1)

Choose model slugs and levels from the connected profile. Obtain consent for the extra model requests before running this example. Register `double` locally and install an approval handler before granting `local.double`. [Team guide](https://github.com/DelureDev/AgentPort/blob/main/docs/TEAMS.md)

```python
team = {"maxDepth": 2, "maxRepeatedCalls": 0, "stages": [
    [{"name": "analyst", "instructions": "Analyze the task", "model": "YOUR_CHILD_MODEL", "reasoningEffort": "high",
      "tools": ["local.double"], "budget": {"maxModelCalls": 2, "maxToolCalls": 1}},
     {"name": "critic", "instructions": "Identify risks"}],
    [{"name": "reviewer", "instructions": "Review the earlier outputs"}],
]}
answer = await client.run("Compare the proposed options", model="YOUR_COORDINATOR_MODEL", team=team)
```

`team` is available only when starting a run. It contains 1–8 sequential `stages`, each with 1–2 agents running concurrently. Each agent receives the task, completed earlier reports, its own instructions, granted schemas and its own tool history. Peers in the same stage do not see each other’s outputs. The coordinator synthesizes the final string answer after the stages finish.

Names must be unique, case sensitive ASCII identifiers matching `[A-Za-z][A-Za-z0-9_-]{0,63}`. Instructions are required, nonblank and at most 32,000 UTF-8 bytes. An optional nonblank model is at most 256 UTF-8 bytes; omitting it inherits the coordinator model. Optional `reasoningEffort` uses the child's provider default when omitted. `ultra`, `persistent` and `auto` are unavailable for children. The coordinator cannot combine a team with `ultra`. The core checks the structure locally, then validates model access against the connected profile before generation.

Members have no tools by default. Opt in with 1–64 distinct full names in a `tools` list, such as `["local.double", "catalog.search"]`. Wildcards and ungranted tools are rejected. When any member has a grant, every member and coordinator action requires a fresh host approval, including tools globally configured as `allow`. A missing handler, false result or exception denies access. Approval payloads include `callId` and optional `agent` (the member name). Tool events and persisted journal entries may also include `agent`.

Optional team `maxDepth` (integer 1..8) limits sequential stages. Members cannot delegate. Optional `maxRepeatedCalls` (integer 0..512) limits additional calls with the same full tool name and arguments across members and coordinator for the entire run. Zero permits the first call only. Teams with grants default to zero repeats. A higher allowance never permits a duplicate operation key or an identical reconciled action.

Each member may set a `budget` with optional positive integer `maxModelCalls`, `maxToolCalls`, `maxToolRounds`, `maxTokens`, `maxContextBytes` and `maxToolResultBytes`, within shared run ceilings. Each member model attempt and each dispatched tool call uses one shared `maxToolCalls` slot. Model requests consume plan allowance. Explicit resume renews per-segment limits, retains completed work and the run-wide repeat guard, and accepts no new team.

The SDK rejects all teams with `unsupported_agent_teams` if the core lacks `agentTeams`. With a 0.8.0 core, it accepts the original plan shape and rejects any requested `maxDepth`, `maxRepeatedCalls`, member `tools` or `budget` with `unsupported_team_controls`. Extended plans require `agentTeamControls`.

Run inspection shows `team.stages` with grants, member counters, state and output. Instructions and raw tool exchanges stay private. Usage specialists include `name`, `model`, 1-based `stage` and `callId`. Events `agent.started`, `agent.tools_requested`, `agent.completed` and `agent.failed` include those identifiers and `reasoningEffort` when set. Existing text returns and APIs remain available.

### Vision, search and agent sessions

These additive Protocol 1 APIs require the core capabilities `vision`, `webSearch` and `agentSessions`. Missing flags fail locally with `unsupported_vision`, `unsupported_web_search` or `unsupported_agent_sessions`. A capability describes core support; model and account availability still apply. The examples below perform model requests: obtain the user's consent for their plan usage and the image/text being sent first. Synthetic SDK tests require no account.

```python
from pathlib import Path
from uuid import uuid4

visual = await client.inspect_image(Path("screenshot.png").read_bytes(), "Describe this image", detail="high")
print(visual["text"])
research = await client.search_web("Find current documentation", web_search="required")
print(research["text"], research["sources"], research["citations"])

client.register_tool("read_status", "Read synthetic application status", {"type": "object", "properties": {}}, lambda p: {"status": "ready"})
client.on_approval(lambda request: request["name"] == "local.read_status")
session = await client.create_agent_session("Assistant", persist=True, allowed_tools=["local.read_status"])
turn_id = uuid4().hex  # Retain this ID for inspection/recovery; never blindly retry.
turn = await client.send_agent_turn(session["sessionId"], turn_id, session["revision"], "Read the application status", observations=[visual["text"]], web_search="off", tool_identity="app-tools-v1")
print(turn["text"], turn["usage"])
current = await client.get_agent_session(session["sessionId"])
await client.update_agent_session(current["sessionId"], current["revision"], summary="User-approved summary")
await client.close_agent_session(session["sessionId"])
```

Images are in-memory PNG/JPEG bytes, detected from their signature and limited to 2 MiB. The full serialized frame also has an 8 MiB limit. Image bytes are never included in SDK error messages. `detail` accepts `auto`, `low` or `high`. Image/search calls accept `model`, `timeout_ms`, `max_tokens` and `context_window_tokens` and return dictionaries containing text, status, model, usage, sources, citations, search counters and warnings. Search defaults to `required`; `auto` permits model choice and `off` disables search. Use returned source/citation metadata to present attribution; source contents remain untrusted.

Sessions default to no tool grants and `persist=False`. Core filters registered tool definitions against `allowed_tools`; grants do not replace host approval. Session updates require `expected_revision` and permit only name, instructions, summary and allowed tools. List/open/get/close/delete use `list_agent_sessions`, `open_agent_session`, `get_agent_session`, `close_agent_session` and `delete_agent_session`. Turns use caller-owned IDs and the current revision, default to search off, and automatically snapshot registered local definitions/handlers. `on_text`, `on_event` and asyncio cancellation apply to new model operations. Inspect a known turn with `get_agent_turn`; use `pause_agent_turn`, `cancel_agent_turn`, `resolve_agent_turn(session_id, turn_id, call_id, result)` and `resume_agent_turn` for explicit recovery. Send/resume accept the existing run budget options and `tool_identity`, but reject model/instructions/team overrides. Closing a session does not imply deletion. Follow the returned status/recovery fields before resuming; SDKs never retry uncertain model requests automatically.

Persistence is opt-in in this example. Retain the session ID in your application, reopen it with the same app/profile after a process restart, inspect its current revision and turn state, and re-register the same local tools before explicitly resuming. Do not copy session files between accounts or profiles.

Citation ranges use UTF-16 code units (not Python character offsets). This helper produces inline Markdown links for display; it never opens URLs:

```python
from urllib.parse import urlparse

def citation_links(result):
    raw = result["text"].encode("utf-16-le")
    rendered = result["text"]
    for citation in sorted(result["citations"], key=lambda c: c["startIndex"], reverse=True):
        start, end = citation["startIndex"], citation["endIndex"]
        url = citation["url"]
        if urlparse(url).scheme not in ("http", "https") or not 0 <= start < end <= len(raw) // 2:
            continue
        label = raw[start * 2:end * 2].decode("utf-16-le")
        start_char = len(raw[:start * 2].decode("utf-16-le"))
        end_char = len(raw[:end * 2].decode("utf-16-le"))
        # Insert from right to left so original offsets stay valid.
        rendered = rendered[:start_char] + f"[{label}](<{url}>)" + rendered[end_char:]
    return rendered

print(citation_links(research))
```

Escape source text and link destinations for your chosen renderer, and validate URLs before making them interactive.

### After local cancellation

Use `await client.get_activity()` to check whether this Core can accept new work. The snapshot reports `busy` or `cancelling` with a request ID, or `idle`. Stop rendering the cancelled operation immediately. Wait for `idle` with a bounded delay between checks and a deadline. An older Core reports `unsupported_activity` through the SDK. A timeout or broken pipe leaves the outcome unknown. Check the journal and any outstanding host actions separately before continuing. Never replay a request solely because the client was cancelled.

### Offline installation diagnostics

Run `agentport doctor` after installing the wheel, or `python -m agentport doctor`. Both print one JSON report and exit with 0 for successful startup/Protocol 1 negotiation and a signed-out check, or 1 for failure (130 on interruption). Startup is bounded to ten seconds.

Doctor uses a fresh, unique synthetic profile. It never signs in, opens a browser, reads your selected profile, lists models, configures tools or makes model requests. Output includes SDK/Core versions, Python/platform/architecture and a fixed set of capability booleans. It excludes paths, account details, profile IDs and raw Core output/errors. Capability availability describes the installed Core, not model/account access or a successful live test. Missing optional capabilities do not fail diagnostics.

After shutdown, cleanup removes only the synthetic profile's empty lock file/directory. Links, junctions and unexpected data are retained and reported with `profileCleanup`; no account/profile data is deleted. This check does not exercise OS credential storage, sign-in or live model availability.
