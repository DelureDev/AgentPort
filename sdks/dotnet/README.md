# AgentPort .NET SDK

.NET 8+, no package dependencies. Install `AgentPort.win-x64`, `AgentPort.osx-arm64`,
`AgentPort.linux-x64` or `AgentPort.linux-arm64` for the deployment target.
Each package contains one native core. Linux requires glibc >= 2.35.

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

```csharp
using AgentPort;

static bool Consent(string prompt)
{
    if (Console.IsInputRedirected || Console.IsOutputRedirected) return false;
    Console.Write($"{prompt} [y/N] ");
    return string.Equals(Console.ReadLine()?.Trim(), "y", StringComparison.OrdinalIgnoreCase);
}

await using var client = new AgentPortClient("My App");
var session = await client.GetSessionAsync();
if (session?["warning"] is { } warning) Console.WriteLine(warning);
if (session?["state"]?.GetValue<string>() != "connected" &&
    Consent("Connect in your browser and grant ongoing access to your ChatGPT plan?"))
{
    session = await client.SignInAsync();
    if (session?["warning"] is { } loginWarning) Console.WriteLine(loginWarning);
}
if (session?["state"]?.GetValue<string>() != "connected")
    Console.WriteLine($"Not connected: {session?["state"]}");
else if (Consent("Send Hello! to OpenAI using plan allowance and possible extra credits?"))
    Console.WriteLine(await client.ChatAsync("Hello!"));
```

Methods: `GetSessionAsync`, `ListModelsAsync`, `ChatAsync`, `ClearAsync`,
`RegisterTool`, `RunAsync`, `ResumeAfterLimitAsync`, `SignOutAsync`, `CloseAsync`.
All RPC methods accept a cancellation token. Conversations accept optional model,
instructions and timeoutMs. The `OnText` event receives deltas. RegisterTool takes
name, description, a System.Text.Json.Nodes.JsonObject JSON Schema and either a
synchronous or Task-returning handler accepting JsonObject and returning JsonNode.
Handlers run away from the RPC reader. Dispose the client to terminate its child.
Do not use a disposed client. Exceptions expose only core error codes.

Build: `dotnet build sdks/dotnet/AgentPort/AgentPort.csproj`.
Test: `dotnet run --project sdks/dotnet/tests/Tests.csproj`.
Pack: `dotnet pack sdks/dotnet/AgentPort/AgentPort.csproj -c Release -o DIST -p:CoreBinaries=ABSOLUTE_DIRECTORY -p:CoreRid=win-x64 -p:CoreNotices=NOTICES_PATH`.
CoreBinaries must have the selected RID directory with agentport-core (Windows .exe).
Packaging fails if any binary is missing. No installation scripts run. At runtime
the client restores the Unix user executable permission before launching the core.

For an already connected user, after consent to model use and any tool actions:

```csharp
using System.Text.Json.Nodes;
client.OnText += delta => Console.Write(delta);
client.RegisterTool("lookup", "Look up an item",
    new JsonObject { ["type"] = "object" },
    (JsonObject arguments) => new JsonObject { ["name"] = "Example" });
Console.WriteLine(await client.RunAsync("Look up item 1"));
```

Use a lambda returning `Task<JsonNode?>` for asynchronous tool handlers. Callbacks
may run on worker threads; synchronize application UI updates as appropriate.
Tool callbacks already running when the client closes may finish independently;
the client does not block disposal waiting for application code.

Packages include MIT metadata, LICENSE and the required third-party notices at the package root.

## Configuration, external tools and memory

For a complete offline MCP example with a sample server, refusal and
host-approved execution, see [the inventory examples](https://github.com/DelureDev/AgentPort/tree/main/examples).
These examples use installed artifacts and require no sign-in, model requests or memory writes.

For a connected chat, use the sign-in flow at the top of this README before
calling chat/run. Configuration alone does not authenticate a session.

See the [MCP guide](https://github.com/DelureDev/AgentPort/blob/main/docs/MCP.md)
for trusted server configuration and permissions.

Use `await client.ConfigureFileAsync("agentport.json")` to explicitly load trusted JSON.
All new RPC methods accept a `CancellationToken`; use a timed token for timeouts.
`OnApproval` accepts synchronous or asynchronous boolean handlers.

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

```csharp
client.OnEvent += e => Console.WriteLine(e["type"]);
await client.RunAsync("Complete the task", maxToolRounds: 20,
    maxToolCalls: 64, timeoutMs: 600000, persist: true);
await client.PauseAsync(runId);
await client.ResumeAsync(runId, maxToolRounds: 20, timeoutMs: 600000);
await client.CancelAsync(runId);
await client.GetRunAsync(runId); await client.ListRunsAsync();
await client.ResolveRunAsync(runId, callId, verifiedResult);
await client.DeleteRunAsync(runId);
// AgentPortException.Code and .ErrorData retain structured recovery information.
```

### Reasoning effort

```csharp
var models = (await client.ListModelsAsync())!.AsArray();
var model = models.FirstOrDefault(m => m?["reasoningEfforts"] is System.Text.Json.Nodes.JsonArray levels && levels.Count > 0);
if (model != null)
{
    var slug = model["slug"]!.GetValue<string>();
    var level = model["reasoningEfforts"]![0]!.GetValue<string>();
    await client.ChatAsync("Compare options", model: slug, reasoningEffort: level);
    await client.RunAsync("Compare options", model: slug, reasoningEffort: level);
}
await client.ChatAsync("Continue"); // automatic model and provider effort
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

Chat, run and resume accept `maxTokens`, `contextWindowTokens` and `autoCompact`. Use `GetUsageAsync()` to inspect consumption. Manage snapshots with `SaveChatAsync(chatId)`, `RestoreChatAsync(chatId)`, `DeleteChatAsync(chatId)`, `ListChatsAsync()`. Token budgets cover total input + output per segment (1..1,000,000,000), reset on resume, and block the next request boundary. An in-flight response can exceed the threshold. They do not set provider `max_output_tokens`. Context overrides accept 256..100,000,000 tokens. Automatic compaction is opt-in (default off) and deterministic, without extra inference.

Usage returns the last turn or segment report, or null. Report fields include model/runId, totals, coordinator, optional specialists, segment, maxTokens/remainingTokens, context estimate/window/percent/source, compactions and warning codes. Counts include requests/reportedRequests, input/output/totalTokens and nullable cachedInputTokens (already included in input). Unreported requests are excluded from token figures. Run totals accumulate across resumes. The getRun and listRuns methods expose optional usage, and runs emit `usage.updated`. getUsage additionally includes optional byModel process/session totals. Context percent is approximate. Unknown windows produce null.

Saved chat IDs contain 1..64 ASCII letters, digits, underscores or hyphens. Explicit saves are encrypted and private to the account/profile. Saving overwrites, restoring replaces active chat, and clear only clears memory. Save/restore/delete return null. Listing returns `{chatId, updatedAtMs, turns}` entries. Older cores reject token features locally with `unsupported_token_usage` and saved chats with `unsupported_chat_storage`. Protocol 1 and existing text returns are unchanged.

### Custom agent teams (0.8.1)

Choose model slugs and levels from the connected profile. Obtain consent for the extra model requests before running this example. Register `double` locally and install an approval handler before granting `local.double`. [Team guide](https://github.com/DelureDev/AgentPort/blob/main/docs/TEAMS.md)

```csharp
var team = new AgentTeam(new TeamAgent[][] {
    new[] { new TeamAgent("analyst", "Analyze the task", "YOUR_CHILD_MODEL", "high") {
        Tools = new[] { "local.double" }, Budget = new TeamBudget { MaxModelCalls = 2, MaxToolCalls = 1 } },
            new TeamAgent("critic", "Identify risks") },
    new[] { new TeamAgent("reviewer", "Review the earlier outputs") }
}) { MaxDepth = 2, MaxRepeatedCalls = 0 };
string answer = await client.RunAsync("Compare the proposed options", model: "YOUR_COORDINATOR_MODEL", team: team);
```

`team` is available only when starting a run. It contains 1–8 sequential `stages`, each with 1–2 agents running concurrently. Each agent receives the task, completed earlier reports, its own instructions, granted schemas and its own tool history. Peers in the same stage do not see each other’s outputs. The coordinator synthesizes the final string answer after the stages finish.

Names must be unique, case sensitive ASCII identifiers matching `[A-Za-z][A-Za-z0-9_-]{0,63}`. Instructions are required, nonblank and at most 32,000 UTF-8 bytes. An optional nonblank model is at most 256 UTF-8 bytes; omitting it inherits the coordinator model. Optional `reasoningEffort` uses the child's provider default when omitted. `ultra`, `persistent` and `auto` are unavailable for children. The coordinator cannot combine a team with `ultra`. The core checks the structure locally, then validates model access against the connected profile before generation.

Members have no tools by default. Opt in with 1–64 distinct full names in a `tools` list, such as `["local.double", "catalog.search"]`. Wildcards and ungranted tools are rejected. When any member has a grant, every member and coordinator action requires a fresh host approval, including tools globally configured as `allow`. A missing handler, false result or exception denies access. Approval payloads include `callId` and optional `agent` (the member name). Tool events and persisted journal entries may also include `agent`.

Optional team `maxDepth` (integer 1..8) limits sequential stages. Members cannot delegate. Optional `maxRepeatedCalls` (integer 0..512) limits additional calls with the same full tool name and arguments across members and coordinator for the entire run. Zero permits the first call only. Teams with grants default to zero repeats. A higher allowance never permits a duplicate operation key or an identical reconciled action.

Each member may set a `budget` with optional positive integer `maxModelCalls`, `maxToolCalls`, `maxToolRounds`, `maxTokens`, `maxContextBytes` and `maxToolResultBytes`, within shared run ceilings. Each member model attempt and each dispatched tool call uses one shared `maxToolCalls` slot. Model requests consume plan allowance. Explicit resume renews per-segment limits, retains completed work and the run-wide repeat guard, and accepts no new team.

The SDK rejects all teams with `unsupported_agent_teams` if the core lacks `agentTeams`. With a 0.8.0 core, it accepts the original plan shape and rejects any requested `maxDepth`, `maxRepeatedCalls`, member `tools` or `budget` with `unsupported_team_controls`. Extended plans require `agentTeamControls`.

Run inspection shows `team.stages` with grants, member counters, state and output. Instructions and raw tool exchanges stay private. Usage specialists include `name`, `model`, 1-based `stage` and `callId`. Events `agent.started`, `agent.tools_requested`, `agent.completed` and `agent.failed` include those identifiers and `reasoningEffort` when set. Existing text returns and APIs remain available.

### Vision, search and agent sessions

These additive Protocol 1 APIs require `vision`, `webSearch` and `agentSessions`. Missing flags fail locally with `unsupported_vision`, `unsupported_web_search` or `unsupported_agent_sessions`. Core support does not guarantee model/account availability. Obtain user consent for plan usage and the image/text being sent before running these model requests. Synthetic SDK checks need no account.

```csharp
var visual = await client.InspectImageAsync(await File.ReadAllBytesAsync("screenshot.png"), "Describe this image", detail: "high");
var research = await client.SearchWebAsync("Find current documentation", webSearch: "required");
Console.WriteLine(research?["text"]);
Console.WriteLine(research?["sources"]);
client.RegisterTool("read_status", "Read synthetic application status", new JsonObject {
    ["type"] = "object", ["properties"] = new JsonObject()
}, p => Task.FromResult<JsonNode?>(new JsonObject {["status"] = "ready"}));
client.OnApproval(p => p["name"]?.GetValue<string>() == "local.read_status");
var session = await client.CreateAgentSessionAsync("Assistant", persist: true, allowedTools: new[] {"local.read_status"});
var sessionId = session!["sessionId"]!.GetValue<string>();
var turnId = Guid.NewGuid().ToString("N"); // Retain for inspection/recovery; never blindly retry.
var turn = await client.SendAgentTurnAsync(sessionId, turnId, session["revision"]!.GetValue<int>(), "Read the application status", new JsonObject {
    ["observations"] = new JsonArray(visual!["text"]!.GetValue<string>()), ["webSearch"] = "off", ["toolIdentity"] = "app-tools-v1"
});
Console.WriteLine(turn?["text"]);
var current = await client.GetAgentSessionAsync(sessionId);
await client.UpdateAgentSessionAsync(sessionId, current!["revision"]!.GetValue<int>(), new JsonObject {["summary"] = "User-approved summary"});
await client.CloseAgentSessionAsync(sessionId);
```

Add `using System.Text.Json.Nodes;` for the JSON types. Results are `JsonNode` objects retaining text, status, model, usage, sources, citations, search counters and warnings. Present source/citation metadata as attribution and treat sources as untrusted. Images are PNG/JPEG byte arrays detected by signature, limited to 2 MiB and the 8 MiB serialized frame limit. `detail` accepts `auto`, `low` and `high`. Image/search calls support model, timeout and token/context budgets and `CancellationToken`, plus the existing `OnText` event. Search defaults to `required`; `auto` permits model choice and `off` disables it.

Sessions default to `persist: false` and no tool grants. Core filters snapshotted registered definitions/handlers against `allowedTools`; grants do not replace host approval. `UpdateAgentSessionAsync` accepts only name, instructions, summary and allowedTools in its changes object and requires an expected revision. Lifecycle operations are `ListAgentSessionsAsync`, `GetAgentSessionAsync`, `OpenAgentSessionAsync`, `CloseAgentSessionAsync` and `DeleteAgentSessionAsync`. Retain caller-owned turn IDs and revisions for `GetAgentTurnAsync`, `PauseAgentTurnAsync`, `CancelAgentTurnAsync`, `ResolveAgentTurnAsync(sessionId, turnId, callId, result)` and `ResumeAgentTurnAsync`. Send/resume JSON options accept existing run budgets and toolIdentity, reject unsupported overrides and preserve cancellation, `OnText` and `OnEvent`. Send also accepts observations and webSearch (default off). Closing does not imply deletion. Inspect status/recovery before explicit resume; SDKs never automatically retry uncertain requests.

Persistence is opt-in in this example. Retain the session ID in your application, reopen it with the same app/profile after a process restart, inspect its current revision and turn state, and re-register the same local tools before explicitly resuming. Do not copy session files between accounts or profiles.

Citation indices are UTF-16 code units, matching .NET strings. Format inline Markdown links for display without opening them:

```csharp
var text = research!["text"]!.GetValue<string>();
var linked = text;
foreach (var citation in research["citations"]!.AsArray().OrderByDescending(c => c!["startIndex"]!.GetValue<int>())) {
    var start = citation!["startIndex"]!.GetValue<int>();
    var end = citation["endIndex"]!.GetValue<int>();
    var url = citation["url"]!.GetValue<string>();
    if (!Uri.TryCreate(url, UriKind.Absolute, out var uri) || uri.Scheme is not ("http" or "https") || start < 0 || end <= start || end > text.Length) continue;
    linked = linked[..start] + $"[{text[start..end]}](<{url}>)" + linked[end..];
}
Console.WriteLine(linked);
```

Escape source text and link destinations for your chosen renderer, and validate URLs before making them interactive.

### After local cancellation

Use `await client.GetActivityAsync()` to check whether this Core can accept new work. The snapshot reports `busy` or `cancelling` with a request ID, or `idle`. Stop rendering the cancelled operation immediately. Wait for `idle` with a bounded delay between checks and a deadline. An older Core reports `unsupported_activity` through the SDK. A timeout or broken pipe leaves the outcome unknown. Check the journal and any outstanding host actions separately before continuing. Never replay a request solely because the client was cancelled.
