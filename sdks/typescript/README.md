# AgentPort TypeScript and JavaScript SDK

Node.js 22+; ESM, TypeScript declarations, and no runtime dependencies. The private
`@agentport/connector` 0.2.0 archive includes native cores for Windows x64, macOS
ARM64, and Linux x64/ARM64 (glibc >= 2.35). No postinstall or downloads run.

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
npm.cmd --prefix sdks/typescript run pack:native -- --binaries "$PWD/out/cores" --output "$PWD/out/packages"
```

The binaries directory must contain all four nonempty files:
`win-x64/agentport-core.exe`, `osx-arm64/agentport-core`,
`linux-x64/agentport-core`, `linux-arm64/agentport-core`.
The pack command builds current sources and stages a complete archive. Ordinary
`npm pack` checks completeness and refuses a source tree without native cores.
Install the resulting archive with `npm install --ignore-scripts PATH.tgz`.
At launch, the SDK chooses its own bundled executable by OS/architecture and
restores Unix user execute permission. It never searches PATH or accepts a core
path environment override. Unsupported platforms fail explicitly.

If `BINARIES/THIRD_PARTY_NOTICES.md` exists, the native pack command includes it at
the archive root. The archive always includes the SDK's MIT license.
