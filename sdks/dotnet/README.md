# AgentPort .NET SDK

.NET 8+, no package dependencies. Install `AgentPort.win-x64`, `AgentPort.osx-arm64`,
`AgentPort.linux-x64` or `AgentPort.linux-arm64` for the deployment target.
Each package contains one native core. Linux requires glibc >= 2.35.

```csharp
using AgentPort;
await using var client = new AgentPortClient("My App");
var session = await client.GetSessionAsync();
if (session?["state"]?.GetValue<string>() != "connected") session = await client.SignInAsync();
if (session?["state"]?.GetValue<string>() == "connected")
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

## Configuration, external tools and memory (0.3)

```csharp
await using var client = new AgentPortClient("Example");
await client.ConfigureAsync(new() { ["provider"] = "chatgpt", ["memory"] = true });
client.OnApproval((JsonObject request) => false); // Supply your own explicit consent UI.
await client.RememberAsync("example", "A synthetic note");
var answer = await client.ChatAsync("Use my note", memoryKeys: new[] { "example" });
var tools = await client.ListToolsAsync();
using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
if (tools!.AsArray().Count > 0)
    await client.CallToolAsync(tools[0]!["name"]!.GetValue<string>(), new(), timeout.Token);
await client.ForgetAsync("example");
```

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
