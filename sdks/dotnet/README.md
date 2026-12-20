# AgentPort .NET SDK

.NET 8+, no package dependencies. The AgentPort NuGet package includes native
cores for win-x64, osx-arm64, linux-x64 and linux-arm64 (Linux glibc >= 2.35).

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
Pack: `dotnet pack sdks/dotnet/AgentPort/AgentPort.csproj -c Release -o DIST -p:CoreBinaries=ABSOLUTE_DIRECTORY`.
CoreBinaries must have each RID subdirectory with agentport-core (Windows .exe).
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

Packages include MIT metadata and LICENSE. If
`CoreBinaries/THIRD_PARTY_NOTICES.md` exists, packing includes it at the package root.
