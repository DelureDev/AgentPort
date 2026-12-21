# AgentPort Python SDK

Python 3.10+; no runtime dependencies. Install the wheel matching your platform.

For AgentPort 0.6.0, use a local build
or a [verified archive](https://github.com/DelureDev/AgentPort/blob/main/docs/SIGNING.md)
from the official GitHub release. No registry package has been published.
[Build locally](https://github.com/DelureDev/AgentPort/blob/main/docs/LOCAL-BUILD.md).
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


Version 0.6.0 keeps protocol 1 and existing defaults: segment timeout 120000 ms,
3 tool rounds, 16 tool calls. `timeoutMs` is 1..86400000; `modelTimeoutMs`
(1..86400000) limits each model request, and omission inherits the remaining
segment budget. Run/resume accept `maxStagnantRounds` (0..512, default 3;
0 disables), and tool rounds/calls up to 512. Python uses snake_case.

Higher usage is opt-in: select an explicit model and `reasoningEffort: "ultra"`
or `"persistent"` (Python `reasoning_effort`; .NET named `reasoningEffort`).
Ultra delegation and Persistent extended reasoning require provider support.
These efforts and long-run budgets require the corresponding core capability;
older cores are rejected locally without silently downgrading effort.
Use protected checkpoints with `persist: true` and a stable `toolIdentity` when
using inline tools. Resume retains the original model and effort. Only an explicit
resume `renewDeadline: true` (Python `renew_deadline=True`) authorizes one new
24-hour window for an expired Persistent run; otherwise omit it.
