# AgentPort TypeScript and JavaScript SDK

For Node.js 22+ with ESM and TypeScript declarations. The
`@agentport/connector` local tarball includes one native core. Choose your
platform (win-x64, osx-arm64, linux-x64 or linux-arm64, glibc >= 2.35).
Installation runs no scripts or downloads. There are no runtime dependencies.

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

```typescript
client.onEvent(async event => console.log(event.seq, event.type));
await client.run('Complete the task', { maxToolRounds: 20, maxToolCalls: 64,
  timeoutMs: 600000, persist: true });
await client.pause(runId);
await client.resume(runId, { maxToolRounds: 20, timeoutMs: 600000 });
await client.cancel(runId);
await client.getRun(runId); await client.listRuns();
await client.resolveRun(runId, callId, verifiedResult);
await client.deleteRun(runId);
// AgentPortError.code and .data retain structured recovery information.
```

`Config.parallelTools` names tools the host attests are independent reads.
`Config.operationKeys` maps qualified tool names to an existing string argument
used as the operation key. These are explicit host assertions, not inferred guarantees.

### Reasoning effort

```ts
const models = await client.listModels();
const model = models.find(m => m.reasoningEfforts?.length);
if (model) {
  const reasoningEffort = model.reasoningEfforts![0];
  await client.chat('Compare options', { model: model.slug, reasoningEffort });
  await client.run('Compare options', { model: model.slug, reasoningEffort });
}
await client.chat('Continue'); // automatic model and provider effort
```

Omitting the level uses provider defaults for that turn. A level requires an explicit model. Missing `reasoningEfforts` means an empty list. `defaultReasoningEffort`, when supplied, is informational. Explicit effort on an older core fails locally with `unsupported_reasoning_effort`. Resume preserves the saved model and effort and accepts no overrides.

### Ultra and longer runs

Choose an explicit model that lists `ultra` and set `reasoningEffort: "ultra"`.
The coordinator can delegate independent tasks to two specialists at a time.
AgentPort uses the same model at `max` for all three. Each specialist receives
the assigned task without tools and uses one call and extra plan allowance.

Start and resume accept up to 512 tool rounds and 512 calls. The defaults
remain 3 rounds, 16 calls and 120 seconds. Set `timeoutMs` to allow up to
24 hours. Use `modelTimeoutMs` to cap each response within the remaining time.
By default the core pauses before repeating the same actions after three
identical batches and results. Review `no_progress` before resuming.
Set `maxStagnantRounds` from 1 to 512 or use 0 for intentional polling.

Ultra and extended limits require matching core capabilities. The SDK rejects
unsupported requests locally. Persistent reasoning is deferred. Checkpoint
storage remains available with `persist` and a stable `toolIdentity` for
inline tools. Resume retains the original model and effort.

### Token usage and saved chats (0.7.0)

Chat, run and resume accept `maxTokens`, `contextWindowTokens` and `autoCompact`. Use `getUsage()` to inspect consumption. Manage snapshots with `saveChat(chatId)`, `restoreChat(chatId)`, `deleteChat(chatId)`, `listChats()`. Token budgets cover total input + output per segment (1..1,000,000,000), reset on resume, and block the next request boundary. An in-flight response can exceed the threshold. They do not set provider `max_output_tokens`. Context overrides accept 256..100,000,000 tokens. Automatic compaction is opt-in (default off) and deterministic, without extra inference.

Usage returns the last turn or segment report, or null. Report fields include model/runId, totals, coordinator, optional specialists, segment, maxTokens/remainingTokens, context estimate/window/percent/source, compactions and warning codes. Counts include requests/reportedRequests, input/output/totalTokens and nullable cachedInputTokens (already included in input). Unreported requests are excluded from token figures. Run totals accumulate across resumes. The getRun and listRuns methods expose optional usage, and runs emit `usage.updated`. getUsage additionally includes optional byModel process/session totals. Context percent is approximate. Unknown windows produce null.

Saved chat IDs contain 1..64 ASCII letters, digits, underscores or hyphens. Explicit saves are encrypted and private to the account/profile. Saving overwrites, restoring replaces active chat, and clear only clears memory. Save/restore/delete return null. Listing returns `{chatId, updatedAtMs, turns}` entries. Older cores reject token features locally with `unsupported_token_usage` and saved chats with `unsupported_chat_storage`. Protocol 1 and existing text returns are unchanged.

### Custom agent teams (0.8.1)

Choose model slugs and levels from the connected profile. Obtain consent for the extra model requests before running this example. Register `double` locally and install an approval handler before granting `local.double`. [Team guide](https://github.com/DelureDev/AgentPort/blob/main/docs/TEAMS.md)

```ts
import type { AgentTeam } from '@agentport/connector';
const team: AgentTeam = { maxDepth: 2, maxRepeatedCalls: 0, stages: [
  [{ name: 'analyst', instructions: 'Analyze the task', model: 'YOUR_CHILD_MODEL', reasoningEffort: 'high',
     tools: ['local.double'], budget: { maxModelCalls: 2, maxToolCalls: 1 } },
   { name: 'critic', instructions: 'Identify risks' }],
  [{ name: 'reviewer', instructions: 'Review the earlier outputs' }],
] };
const answer = await client.run('Compare the proposed options', { model: 'YOUR_COORDINATOR_MODEL', team });
```

`team` is available only when starting a run. It contains 1–8 sequential `stages`, each with 1–2 agents running concurrently. Each agent receives the task, completed earlier reports, its own instructions, granted schemas and its own tool history. Peers in the same stage do not see each other’s outputs. The coordinator synthesizes the final string answer after the stages finish.

Names must be unique, case sensitive ASCII identifiers matching `[A-Za-z][A-Za-z0-9_-]{0,63}`. Instructions are required, nonblank and at most 32,000 UTF-8 bytes. An optional nonblank model is at most 256 UTF-8 bytes; omitting it inherits the coordinator model. Optional `reasoningEffort` uses the child's provider default when omitted. `ultra`, `persistent` and `auto` are unavailable for children. The coordinator cannot combine a team with `ultra`. The core checks the structure locally, then validates model access against the connected profile before generation.

Members have no tools by default. Opt in with 1–64 distinct full names in a `tools` list, such as `["local.double", "catalog.search"]`. Wildcards and ungranted tools are rejected. When any member has a grant, every member and coordinator action requires a fresh host approval, including tools globally configured as `allow`. A missing handler, false result or exception denies access. Approval payloads include `callId` and optional `agent` (the member name). Tool events and persisted journal entries may also include `agent`.

Optional team `maxDepth` (integer 1..8) limits sequential stages. Members cannot delegate. Optional `maxRepeatedCalls` (integer 0..512) limits additional calls with the same full tool name and arguments across members and coordinator for the entire run. Zero permits the first call only. Teams with grants default to zero repeats. A higher allowance never permits a duplicate operation key or an identical reconciled action.

Each member may set a `budget` with optional positive integer `maxModelCalls`, `maxToolCalls`, `maxToolRounds`, `maxTokens`, `maxContextBytes` and `maxToolResultBytes`, within shared run ceilings. Each member model attempt and each dispatched tool call uses one shared `maxToolCalls` slot. Model requests consume plan allowance. Explicit resume renews per-segment limits, retains completed work and the run-wide repeat guard, and accepts no new team.

The SDK rejects all teams with `unsupported_agent_teams` if the core lacks `agentTeams`. With a 0.8.0 core, it accepts the original plan shape and rejects any requested `maxDepth`, `maxRepeatedCalls`, member `tools` or `budget` with `unsupported_team_controls`. Extended plans require `agentTeamControls`.

Run inspection shows `team.stages` with grants, member counters, state and output. Instructions and raw tool exchanges stay private. Usage specialists include `name`, `model`, 1-based `stage` and `callId`. Events `agent.started`, `agent.tools_requested`, `agent.completed` and `agent.failed` include those identifiers and `reasoningEffort` when set. Existing text returns and APIs remain available.

### Vision, search and agent sessions

These additive Protocol 1 APIs require `vision`, `webSearch` and `agentSessions` core capabilities. Missing flags fail locally with `unsupported_vision`, `unsupported_web_search` or `unsupported_agent_sessions`. Model and account availability are separate. Obtain user consent for the plan usage and image/text being sent before running these model requests. Synthetic SDK tests need no account.

```typescript
import { readFile } from 'node:fs/promises';
import { randomUUID } from 'node:crypto';

const visual = await client.inspectImage({image: await readFile('screenshot.png'), text: 'Describe this image', detail: 'high'});
const research = await client.searchWeb('Find current documentation', {webSearch: 'required'});
console.log(research.text, research.sources, research.citations);
client.registerTool('read_status', 'Read synthetic application status', {type: 'object', properties: {}}, () => ({status: 'ready'}));
client.onApproval(request => request.name === 'local.read_status');
const session = await client.createAgentSession('Assistant', {persist: true, allowedTools: ['local.read_status']});
const turnId = randomUUID(); // Retain for inspection/recovery; never blindly retry.
const turn = await client.sendAgentTurn(session.sessionId, turnId, session.revision, 'Read the application status', {observations: [visual.text], webSearch: 'off', toolIdentity: 'app-tools-v1'});
console.log(turn.text, turn.usage);
const current = await client.getAgentSession(session.sessionId);
await client.updateAgentSession(current.sessionId, current.revision, {summary: 'User-approved summary'});
await client.closeAgentSession(session.sessionId);
```

`inspectImage` accepts PNG/JPEG `Uint8Array`/Buffer inputs, detects MIME from the signature, limits bytes to 2 MiB and retains the 8 MiB serialized frame limit. `detail` is `auto`, `low` or `high`. Image/search options include `model`, `timeoutMs`, `maxTokens`, `contextWindowTokens`, `signal` and `onText`. Structured results preserve text, status, model, usage, sources, citations, search counters and warnings. Search defaults to `required`; `auto` permits model choice and `off` disables it. Present source/citation metadata as attribution and treat source contents as untrusted.

Sessions default to `persist: false` and an empty tool grant list. Registered local definitions/handlers are snapshotted for send/resume and filtered by Core against `allowedTools`; grants do not replace approval. `updateAgentSession` permits only name, instructions, summary and allowed tools, with an explicit expected revision. Use `listAgentSessions`, `openAgentSession`, `getAgentSession`, `closeAgentSession` and `deleteAgentSession` for lifecycle operations. Use caller-owned turn IDs and revisions, retain them for `getAgentTurn`, `pauseAgentTurn`, `cancelAgentTurn`, `resolveAgentTurn(sessionId, turnId, callId, result)` and `resumeAgentTurn`. Send/resume accept existing run budgets, `toolIdentity`, `signal` and `onText`, reject unsupported options, and support `onEvent`; send defaults to search off. Closing does not imply deletion. Inspect returned status/recovery before explicit resume. The SDK never automatically retries uncertain requests.

Persistence is opt-in in this example. Retain the session ID in your application, reopen it with the same app/profile after a process restart, inspect its current revision and turn state, and re-register the same local tools before explicitly resuming. Do not copy session files between accounts or profiles.

Citation ranges use UTF-16 code units, matching JavaScript string indices. This formats inline Markdown links for display without opening them:

```typescript
let linked = research.text;
for (const citation of [...research.citations].sort((a, b) => b.startIndex - a.startIndex)) {
  const c = citation;
  if (!/^https?:\/\//i.test(c.url) || c.startIndex < 0 || c.endIndex <= c.startIndex || c.endIndex > research.text.length) continue;
  linked = linked.slice(0, c.startIndex) + `[${research.text.slice(c.startIndex, c.endIndex)}](<${c.url}>)` + linked.slice(c.endIndex);
}
console.log(linked);
```

Escape source text and link destinations for your chosen renderer, and validate URLs before making them interactive.

### After local cancellation

Use `await client.getActivity()` to check whether this Core can accept new work. The snapshot reports `busy` or `cancelling` with a request ID, or `idle`. Stop rendering the cancelled operation immediately. Wait for `idle` with a bounded delay between checks and a deadline. An older Core reports `unsupported_activity` through the SDK. A timeout or broken pipe leaves the outcome unknown. Check the journal and any outstanding host actions separately before continuing. Never replay a request solely because the client was cancelled.
