# AgentPort Python SDK

Python 3.10+; no runtime dependencies. Install the wheel matching your platform.

```python
import asyncio
from agentport import AgentPort

async def main():
    async with AgentPort('My App') as client:
        session = await client.get_session()
        if session['state'] != 'connected':
            session = await client.sign_in()
        if session['state'] == 'connected':
            print(await client.chat('Hello!'))

asyncio.run(main())
```

Methods: `get_session`, `list_models`, `chat`, `clear`, `register_tool`, `run`,
`on_text`, `resume_after_limit`, `sign_out`, `close`. Conversations accept optional
`model`, `instructions`, `timeout_ms`. Cancel the awaiting asyncio task to cancel
the core request. Text handlers receive each delta. Tool handlers receive an
arguments dictionary and return JSON values; synchronous and async handlers work.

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
