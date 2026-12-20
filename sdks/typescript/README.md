# AgentPort TypeScript and JavaScript SDK

For Node.js 22+ with ESM and TypeScript declarations. The
`@agentport/connector` 0.3.1 local tarball includes one native core. Choose your
platform (win-x64, osx-arm64, linux-x64 or linux-arm64, glibc >= 2.35).
Installation runs no scripts or downloads. There are no runtime dependencies.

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

```js
import { AgentPort } from '@agentport/connector';
import { createInterface } from 'node:readline/promises';

async function consent(prompt) {
  if (!process.stdin.isTTY || !process.stdout.isTTY) return false;
  const terminal = createInterface({ input: process.stdin, output: process.stdout });
  try {
    return (await terminal.question(`${prompt} [y/N] `)).trim().toLowerCase() === 'y';
  } catch {
    return false;
  } finally {
    terminal.close();
  }
}

const client = new AgentPort('My App');
try {
  let session = await client.getSession();
  if (session.warning) console.log(session.warning);
  if (session.state !== 'connected' &&
      await consent('Connect in your browser and grant ongoing access to your ChatGPT plan?')) {
    session = await client.signIn();
    if (session.warning) console.log(session.warning);
  }
  if (session.state !== 'connected') console.log('Not connected:', session.state);
  else if (await consent('Send Hello! to OpenAI using plan allowance and possible extra credits?')) {
    console.log(await client.chat('Hello!'));
  }
} finally {
  await client.close();
}
```

For strict TypeScript, type the helper parameter as `prompt: string`. Methods: `getSession`, `signIn`, `signOut`,
`listModels`, `chat`, `run`, `clear`, `resumeAfterLimit`, `registerTool`, `close`.
Sessions expose state and optional email/warning. Models expose slug/display_name.
`chat` and `run` return a string and accept optional `model`, `instructions`,
`timeoutMs`, `signal`, and `onText`. The core chooses a model when omitted.
`timeoutMs` is passed to the core; AbortSignal cancels a pending local request.
Text callbacks are scoped to their request. Exceptions expose safe codes via
`AgentPortError.code`. Always close the client, including on exceptions.

For an already connected user, after consent to model use and any tool actions:

```js
client.registerTool('lookup', 'Look up an item', {
  type: 'object', properties: { id: { type: 'string' } }, required: ['id'],
}, async arguments_ => ({ name: 'Example', id: arguments_.id }));
console.log(await client.run('Look up item 1'));
```

Handlers accept a JSON arguments object and return a JSON value, directly or via
Promise. Handler errors are returned as `tool_failed` without exception details.
Tool execution requires an active run request. Already executing application
callbacks can finish after close; disposal does not wait indefinitely for them.
Keep callbacks short; use asynchronous APIs for I/O.

From the repository root:

```powershell
npm.cmd --prefix sdks/typescript ci --ignore-scripts
npm.cmd --prefix sdks/typescript run build
npm.cmd --prefix sdks/typescript test
npm.cmd --prefix sdks/typescript run pack:native -- --binaries "$PWD/out/cores" --rid win-x64 --notices "$PWD/out/cores/THIRD_PARTY_NOTICES.md" --output "$PWD/out/packages"
```

Supply the selected RID directory with its native executable and the generated notices.
The pack command builds current sources and stages a single-platform archive.
Install the resulting archive with `npm install --ignore-scripts PATH.tgz`.
At launch, the SDK chooses its own bundled executable by OS/architecture and
restores Unix user execute permission. It never searches PATH or accepts a core
path environment override. Unsupported platforms fail explicitly.

Each archive includes third-party notices and the SDK's MIT license.

## Configuration, external tools and memory

For a complete offline MCP example with a sample server, refusal and
host-approved execution, see [the inventory examples](https://github.com/DelureDev/AgentPort/tree/main/examples).
These examples use installed artifacts and require no sign-in, model requests or memory writes.

For a connected chat, use the sign-in flow at the top of this README before
calling chat/run. Configuration alone does not authenticate a session.

See the [MCP guide](https://github.com/DelureDev/AgentPort/blob/main/docs/MCP.md)
for trusted server configuration and permissions.

Use `await client.configureFile('agentport.json')` to explicitly load trusted JSON.
`callTool` accepts `signal` and `timeoutMs` options.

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
