# AgentPort Python SDK

Python 3.10+; no runtime dependencies. Install the wheel matching your platform.

AgentPort 0.3.1 Public Beta is available from source. Use only a local build
or a [verified archive](https://github.com/DelureDev/AgentPort/blob/main/docs/SIGNING.md)
from an official release when available. No registry package has been published.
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
