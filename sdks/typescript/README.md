# AgentPort TypeScript and JavaScript SDK

For Node.js 22+ with ESM and TypeScript declarations. The private
`@agentport/connector` 0.3.0 tarball includes one native core. Choose your
platform (win-x64, osx-arm64, linux-x64 or linux-arm64, glibc >= 2.35).
Installation runs no scripts or downloads. There are no runtime dependencies.

```js
import { AgentPort } from '@agentport/connector';

const client = new AgentPort('My App', { profile: 'default' });
try {
  const current = await client.getSession();
  const session = current.state === 'connected' ? current : await client.signIn();
  if (session.state === 'connected') await client.chat('Hello!', {
    onText: delta => process.stdout.write(delta),
    signal: AbortSignal.timeout(60000),
  });
} finally {
  await client.close();
}
```

The same example works in TypeScript. Methods: `getSession`, `signIn`, `signOut`,
`listModels`, `chat`, `run`, `clear`, `resumeAfterLimit`, `registerTool`, `close`.
Sessions expose state and optional email/warning. Models expose slug/display_name.
`chat` and `run` return a string and accept optional `model`, `instructions`,
`timeoutMs`, `signal`, and `onText`. The core chooses a model when omitted.
`timeoutMs` is passed to the core; AbortSignal cancels a pending local request.
Text callbacks are scoped to their request. Exceptions expose safe codes via
`AgentPortError.code`. Always close the client, including on exceptions.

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

## Configuration, external tools and memory (0.3)

For a complete offline MCP example with a real synthetic server, refusal and
host-approved execution, see [the inventory examples](https://github.com/DelureDev/AgentPort/tree/main/examples).
These examples use installed artifacts and require no sign-in, model requests or memory writes.

For authenticated chat, use the sign-in flow at the top of this README before
calling chat/run. Configuration alone does not authenticate a session.

See the [MCP guide](https://github.com/DelureDev/AgentPort/blob/main/docs/MCP.md)
(also included in the offline archives) for trusted server configuration and permissions.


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
