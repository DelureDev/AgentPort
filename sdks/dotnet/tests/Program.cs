using System.Diagnostics;
using System.Text.Json.Nodes;
using AgentPort;

// This executable is both the test harness and its synthetic subprocess.
if (args.Contains("--fake"))
{
    int staleWrites = 0;
    while (Console.ReadLine() is { } line)
    {
        var f = JsonNode.Parse(line)!;
        if (f["method"] == null) {
            if (f["id"]?.GetValue<string>() is "held-approval" or "held-tool") staleWrites++;
            continue;
        }
        if(f["method"]?.GetValue<string>()=="cancel") {
            foreach(var kind in new[]{"event","text","tool","approve"}) Console.WriteLine(new JsonObject {["jsonrpc"]="2.0",["id"]="cancel-"+kind,["method"]=kind,["params"]=new JsonObject {["requestId"]=f["params"]!["id"]!.DeepClone(),["seq"]=3,["type"]="late",["delta"]="late",["name"]="echo",["arguments"]=new JsonObject(),["server"]="local",["provider"]="chatgpt"}}.ToJsonString());
            continue;
        }
        if (f["method"]?.GetValue<string>() is "run" or "searchWeb" && f["params"]?["text"]?.GetValue<string>() is string callbackMode && callbackMode.StartsWith("callback-")) {
            for(var seq=1;seq<=2;seq++) Console.WriteLine(new JsonObject {["jsonrpc"]="2.0",["method"]="event",["params"]=new JsonObject {["requestId"]=f["id"]!.DeepClone(),["seq"]=seq,["type"]="test"}}.ToJsonString());
            if (callbackMode == "callback-error") {
                Console.WriteLine(new JsonObject {["jsonrpc"]="2.0",["id"]=f["id"]!.DeepClone(),["error"]=new JsonObject {["code"]=-32000,["data"]=new JsonObject {["code"]="cancelled"}}}.ToJsonString());
                continue;
            }
            if(callbackMode!="callback-terminal") continue;
            Console.WriteLine(new JsonObject {["jsonrpc"]="2.0",["id"]=f["id"]!.DeepClone(),["result"]="done"}.ToJsonString());
            foreach(var staleMethod in new[]{"event","text","tool","approve"}) Console.WriteLine(new JsonObject {["jsonrpc"]="2.0",["id"]="late-"+staleMethod,["method"]=staleMethod,["params"]=new JsonObject {["requestId"]=f["id"]!.DeepClone(),["seq"]=3,["type"]="late",["delta"]="late",["name"]="echo",["arguments"]=new JsonObject(),["server"]="local",["provider"]="chatgpt"}}.ToJsonString());
            continue;
        }
        JsonNode? result = null;
        if (f["method"]!.GetValue<string>() == "resumeRun" || f["method"]!.GetValue<string>() == "run" && f["params"]!["text"]!.GetValue<string>() == "agent-test")
        {
            for (var seq = 1; seq <= 3; seq++) Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["method"] = "event", ["params"] = new JsonObject { ["requestId"] = f["id"]!.DeepClone(), ["runId"] = "r1", ["seq"] = seq, ["type"] = "run.failed" } }.ToJsonString());
            Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["id"] = f["id"]!.DeepClone(), ["error"] = new JsonObject { ["code"] = -32000, ["data"] = new JsonObject { ["code"] = "paused", ["runId"] = "r1", ["resumable"] = true } } }.ToJsonString()); continue;
        }
        if (f["method"]?.GetValue<string>() is "chat" or "run" && f["params"]!["text"]?.GetValue<string>() == "effort-echo")
        {
            Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["id"] = f["id"]!.DeepClone(), ["result"] = f["params"]!.ToJsonString() }.ToJsonString()); continue;
        }
        var method = f["method"]?.GetValue<string>() ?? "";
        if (method == "inspectImage" || method == "searchWeb" || method.EndsWith("AgentSession") || method.EndsWith("AgentSessions") || method.EndsWith("AgentTurn"))
        {
            if (f["params"]?["text"]?.GetValue<string>() == "wait") continue;
            if (method is "inspectImage" or "searchWeb" or "sendAgentTurn" or "resumeAgentTurn") Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["method"] = "text", ["params"] = new JsonObject { ["requestId"] = f["id"]!.DeepClone(), ["delta"] = "new-text" } }.ToJsonString());
            if (method is "sendAgentTurn" or "resumeAgentTurn") Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["method"] = "event", ["params"] = new JsonObject { ["requestId"] = f["id"]!.DeepClone(), ["sessionId"] = "s1", ["turnId"] = "t1", ["type"] = "turn.started" } }.ToJsonString());
            var value = method == "listAgentSessions" ? (JsonNode)new JsonArray() : f["params"]!.DeepClone();
            if (f["params"]?["text"]?.GetValue<string>() == "tool-test") {
                Console.WriteLine(new JsonObject { ["jsonrpc"]="2.0", ["id"]="new-tool", ["method"]="tool", ["params"]=new JsonObject { ["requestId"]=f["id"]!.DeepClone(), ["name"]="echo", ["arguments"]=new JsonObject {["value"]="ok"} } }.ToJsonString());
                value["toolResult"] = JsonNode.Parse(Console.ReadLine()!)!["result"]?.DeepClone();
            }
            Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["id"] = f["id"]!.DeepClone(), ["result"] = value }.ToJsonString()); continue;
        }
        switch (f["method"]?.GetValue<string>())

        {
            case "pauseRun": case "cancelRun": case "getRun": case "deleteRun": case "resolveRun": result = f["params"]!.DeepClone(); break;
            case "getUsage": case "saveChat": case "restoreChat": case "deleteChat": result = null; break;
            case "listChats": result = new JsonArray(new JsonObject { ["chatId"] = "saved", ["updatedAtMs"] = 123, ["turns"] = 2 }); break;
            case "listRuns": result = new JsonArray(); break;
            case "initialize": result = new JsonObject { ["protocol"] = 1, ["version"] = f["params"]!["profile"]?.GetValue<string>() == "v080" ? "0.8.0" : "0.8.1", ["capabilities"] = new JsonObject { ["vision"] = f["params"]!["profile"]?.GetValue<string>() != "legacy", ["webSearch"] = f["params"]!["profile"]?.GetValue<string>() != "legacy", ["agentSessions"] = f["params"]!["profile"]?.GetValue<string>() != "legacy", ["agentTeams"] = f["params"]!["profile"]?.GetValue<string>() != "legacy", ["agentTeamControls"] = f["params"]!["profile"]?.GetValue<string>() != "v080", ["tokenUsage"] = f["params"]!["profile"]?.GetValue<string>() != "legacy", ["chatStorage"] = f["params"]!["profile"]?.GetValue<string>() != "legacy", ["longRuns"] = f["params"]!["profile"]?.GetValue<string>() != "legacy", ["ultra"] = true, ["reasoningEffort"] = f["params"]!["profile"]?.GetValue<string>() != "legacy" } }; break;
            case "getSession": case "signIn": case "signOut": result = new JsonObject { ["state"] = "signed-out" }; break;
            case "listModels": result = new JsonArray(new JsonObject { ["slug"] = "fake", ["display_name"] = "Fake" }); break;
            case "chat":
                var text = f["params"]!["text"]!.GetValue<string>();
                if (text == "exit") return;
                if (text == "bad") { Console.WriteLine("oops"); continue; }
                if (text == "wait") continue;
                foreach (var delta in text is "ordered" or "queued" ? new[] { "a", "b", "c" } : new[] { "hello" })
                    Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["method"] = "text", ["params"] = new JsonObject { ["requestId"] = f["id"]!.DeepClone(), ["delta"] = delta } }.ToJsonString());
                if (text == "queued") continue;
                result = JsonValue.Create(text); break;
            case "configure": result = new JsonObject { ["provider"] = f["params"]!["provider"]?.DeepClone() ?? JsonValue.Create("chatgpt"), ["tools"] = new JsonArray() }; break;
            case "listTools": result = new JsonArray(); break;
            case "recall": result = JsonValue.Create("stored"); break;
            case "callTool":
                Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["id"] = "approval-1", ["method"] = "approve", ["params"] = new JsonObject { ["requestId"] = f["id"]!.DeepClone(), ["server"] = "sample", ["name"] = f["params"]!["name"]!.DeepClone(), ["arguments"] = new JsonObject(), ["provider"] = "chatgpt", ["callId"] = "member-call-1", ["agent"] = "analyst" } }.ToJsonString());
                result = JsonNode.Parse(Console.ReadLine()!)!["result"]!.DeepClone(); break;
            case "run":
                Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["id"] = "tool-1", ["method"] = "tool", ["params"] = new JsonObject { ["requestId"] = f["id"]!.DeepClone(), ["name"] = "echo", ["arguments"] = new JsonObject { ["value"] = "ok" }, ["callId"] = "one", ["round"] = 1 } }.ToJsonString());
                result = JsonValue.Create(Console.ReadLine()); break;
            case "cancel": continue;
        }
        if (method == "getSession" && staleWrites != 0) result!["staleWrites"] = staleWrites;
        if (method == "initialize" && f["params"]?["profile"]?.GetValue<string>() == "truthy") result!["capabilities"]!["vision"] = 1;
        if (method == "initialize" && f["params"]?["profile"]?.GetValue<string>() == "no-search") result!["capabilities"]!["webSearch"] = false;
        if (f["method"]?.GetValue<string>() == "initialize" && f["params"]!["profile"]?.GetValue<string>() == "v080") result!["capabilities"]!.AsObject().Remove("agentTeamControls");
        Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["id"] = f["id"]!.DeepClone(), ["result"] = result }.ToJsonString());
    }
    return;
}
ProcessStartInfo Fake()
{
    var info = new ProcessStartInfo(Environment.ProcessPath!);
    if (Path.GetFileNameWithoutExtension(Environment.ProcessPath) == "dotnet") info.ArgumentList.Add(typeof(Program).Assembly.Location);
    info.ArgumentList.Add("--fake"); return info;
}
// A successful second RPC on this synthetic client is a reader barrier.
// Await the blocked request's actual queue tail instead of sleeping.
static Task PendingCallbacks(AgentPortClient client)
{
    var field = typeof(AgentPortClient).GetField("pending",
        System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic)!;
    var pending = (System.Collections.IDictionary)field.GetValue(client)!;
    var request = pending.Values.Cast<object>().Single();
    return (Task)request.GetType().GetProperty("Text")!.GetValue(request)!;
}

void Check(bool ok) { if (!ok) throw new Exception("Assertion failed"); }
// These exact CLR signatures remain available to already compiled callers.
Check(typeof(AgentPortClient).GetMethod("ChatAsync", new[] { typeof(string), typeof(string), typeof(string), typeof(int?), typeof(CancellationToken), typeof(IReadOnlyList<string>) }) != null);
Check(typeof(AgentPortClient).GetMethod("RunAsync", new[] { typeof(string), typeof(string), typeof(string), typeof(int?), typeof(CancellationToken), typeof(IReadOnlyList<string>), typeof(int?), typeof(int?), typeof(int?), typeof(int?), typeof(bool), typeof(bool), typeof(string) }) != null);
var team = new AgentTeam(new TeamAgent[][] {
    new[] { new TeamAgent("analyst", "Analyze", "child-model", "high"), new TeamAgent("critic", "Find risks") },
    new[] { new TeamAgent("reviewer", "Review earlier outputs") }
});
// Keep the 0.8.0 constructor and Deconstruct signatures binary compatible.
Check(typeof(TeamAgent).GetConstructor(new[] { typeof(string), typeof(string), typeof(string), typeof(string) }) != null);
Check(typeof(AgentTeam).GetConstructor(new[] { typeof(IReadOnlyList<IReadOnlyList<TeamAgent>>) }) != null);
Check(typeof(TeamAgent).GetMethod("Deconstruct", new[] { typeof(string).MakeByRefType(), typeof(string).MakeByRefType(), typeof(string).MakeByRefType(), typeof(string).MakeByRefType() }) != null);
Check(typeof(AgentTeam).GetMethod("Deconstruct", new[] { typeof(IReadOnlyList<IReadOnlyList<TeamAgent>>).MakeByRefType() }) != null);
Check(typeof(AgentTeam).Assembly.GetName().Version == new Version(0, 8, 0, 0));
var controls = new[] {
    team with { MaxDepth = 2 }, team with { MaxRepeatedCalls = 0 },
    new AgentTeam(new[] { new[] { new TeamAgent("analyst", "Analyze") { Tools = Array.Empty<string>() } } }),
    new AgentTeam(new[] { new[] { new TeamAgent("analyst", "Analyze") { Tools = new[] { "local.double", "catalog.search" }, Budget = new TeamBudget { MaxModelCalls = 2, MaxToolCalls = 3, MaxToolRounds = 1, MaxTokens = 100, MaxContextBytes = 4096, MaxToolResultBytes = 1024 } } } })
};
foreach (var profile in new[] { "default", "v080" }) {
    await using var controlled = new AgentPortClient("Test", processStartInfo: Fake(), profile: profile);
    Check(JsonNode.Parse(await controlled.RunAsync("effort-echo", team: team))!["team"] != null);
    foreach (var item in controls) {
        if (profile == "v080") {
            try { await controlled.RunAsync("effort-echo", team: item); throw new Exception("Controls accepted by 0.8.0"); }
            catch (AgentPortException e) { Check(e.Code == "unsupported_team_controls"); }
        } else {
            var actual = JsonNode.Parse(await controlled.RunAsync("effort-echo", team: item))!["team"]!;
            Check(actual["maxDepth"]?.GetValue<int>() == item.MaxDepth);
            Check(actual["maxRepeatedCalls"]?.GetValue<int>() == item.MaxRepeatedCalls);
            if (item.Stages[0][0].Budget != null) Check(actual["stages"]![0]![0]!["budget"]!["maxModelCalls"]!.GetValue<int>() == 2);
            if (item.Stages[0][0].Tools != null) Check(actual["stages"]![0]![0]!["tools"]!.AsArray().Count == item.Stages[0][0].Tools!.Count);
        }
    }
}
foreach (var profile in new[] { "default", "legacy" })
{
    await using var teams = new AgentPortClient("Test", processStartInfo: Fake(), profile: profile);
    if (profile == "legacy")
    {
        try { await teams.RunAsync("effort-echo", team: team); throw new Exception("Expected team rejection"); }
        catch (AgentPortException e) { Check(e.Code == "unsupported_agent_teams"); }
    }
    else
    {
        var p = JsonNode.Parse(await teams.RunAsync("effort-echo", team: team, persist: true))!;
        Check(p["persist"]!.GetValue<bool>());
        Check(p["team"]!["stages"]![0]![0]!["model"]!.GetValue<string>() == "child-model");
        Check(p["team"]!["stages"]![0]![0]!["reasoningEffort"]!.GetValue<string>() == "high");
        Check(p["team"]!["stages"]![1]![0]!["name"]!.GetValue<string>() == "reviewer");
        Check(!p["team"]!["stages"]![1]![0]!.AsObject().ContainsKey("model"));
    }
    Check(!JsonNode.Parse(await teams.RunAsync("effort-echo"))!.AsObject().ContainsKey("team"));
}
await using (var budgets = new AgentPortClient("Test", processStartInfo: Fake()))
{
    foreach (var effort in new[] { "ultra" }) {
        var p = JsonNode.Parse(await budgets.RunAsync("effort-echo", model: "fake", reasoningEffort: effort, modelTimeoutMs: 86400000, timeoutMs: 86400000, maxToolRounds: 512, maxToolCalls: 512, maxStagnantRounds: 0))!;
        Check(p["maxStagnantRounds"]!.GetValue<int>() == 0);
    }
    try { await budgets.RunAsync("effort-echo", maxStagnantRounds: -1); throw new Exception("Expected rejection"); } catch (AgentPortException e) { Check(e.Code == "invalid_params"); }
}
foreach (var persistentProfile in new[] { "default", "legacy" })
{
    await using var rejected = new AgentPortClient("Test", processStartInfo: Fake(), profile: persistentProfile);
    try { await rejected.ChatAsync("effort-echo", model: "fake", reasoningEffort: "persistent"); throw new Exception("Expected rejection"); } catch (AgentPortException e) { Check(e.Code == "unsupported_reasoning_effort"); }
    try { await rejected.RunAsync("effort-echo", model: "fake", reasoningEffort: "persistent"); throw new Exception("Expected rejection"); } catch (AgentPortException e) { Check(e.Code == "unsupported_reasoning_effort"); }
}
await using (var legacyBudget = new AgentPortClient("Test", processStartInfo: Fake(), profile: "legacy"))
{
    try { await legacyBudget.RunAsync("effort-echo", modelTimeoutMs: 1); throw new Exception("Expected rejection"); } catch (AgentPortException e) { Check(e.Code == "unsupported"); }
}
foreach (var profile in new[] { "default", "legacy" })
{
    await using var effortClient = new AgentPortClient("Test", processStartInfo: Fake(), profile: profile);
    foreach (var run in new[] { false, true })
    {
        Task<string> Call(string? model = null, string? effort = null) => run
            ? effortClient.RunAsync("effort-echo", model: model, reasoningEffort: effort)
            : effortClient.ChatAsync("effort-echo", model: model, reasoningEffort: effort);
        Check(!JsonNode.Parse(await Call())!.AsObject().ContainsKey("reasoningEffort"));
        try { await Call(effort: "high"); throw new Exception("Expected invalid_params"); }
        catch (AgentPortException e) { Check(e.Code == "invalid_params"); }
        if (profile == "legacy")
        {
            try { await Call("fake", "high"); throw new Exception("Expected unsupported_reasoning_effort"); }
            catch (AgentPortException e) { Check(e.Code == "unsupported_reasoning_effort"); }
        }
        else Check(JsonNode.Parse(await Call("fake", "high"))!["reasoningEffort"]!.GetValue<string>() == "high");
    }
}
await using (var client = new AgentPortClient("Test", processStartInfo: Fake()))
{
    Check((await client.GetSessionAsync())!["state"]!.GetValue<string>() == "signed-out");
    var results = await Task.WhenAll(client.ChatAsync("one"), client.ChatAsync("two"));
    Check(results.SequenceEqual(new[] { "one", "two" }));
    var received = new TaskCompletionSource(); client.OnText += _ => received.TrySetResult();
    await client.ChatAsync("event"); await received.Task.WaitAsync(TimeSpan.FromSeconds(2));
    client.RegisterTool("echo", "Echo", new(), (JsonObject input) => input.DeepClone());
    Check((await client.RunAsync("go")).Contains("ok"));
    client.RegisterTool("echo", "Echo", new(), async (JsonObject input) => { await Task.Yield(); return input.DeepClone(); });
    Check((await client.RunAsync("go")).Contains("ok"));
    client.RegisterTool("echo", "Echo", new(), (Func<JsonObject, JsonNode?>)(_ => throw new Exception("secret")));
    var error = await client.RunAsync("go"); Check(error.Contains("tool_failed") && !error.Contains("secret"));
    client.RegisterTool("echo", "Echo", new(), (JsonObject _) => JsonValue.Create(new string('x', 8 * 1024 * 1024)));
    Check((await client.RunAsync("go")).Contains("tool_failed"));
    try { await client.ChatAsync(new string('x', 8 * 1024 * 1024)); throw new Exception("Expected size error"); } catch (AgentPortException e) { Check(e.Code == "message_too_large"); }
    using var cancel = new CancellationTokenSource(100);
    try { await client.ChatAsync("wait", cancellationToken: cancel.Token); throw new Exception("Expected cancellation"); } catch (OperationCanceledException) { }
    await client.ClearAsync(); await client.ResumeAfterLimitAsync(); await client.SignOutAsync();
}
await using (var client = new AgentPortClient("Test", processStartInfo: Fake()))
{
    await client.GetSessionAsync();
    var waiting = client.ChatAsync("wait");
    await Task.Delay(100);
    await client.CloseAsync();
    try { await waiting; throw new Exception("Expected closed request failure"); } catch (AgentPortException) { }
}
await using (var client = new AgentPortClient("Test", processStartInfo: Fake()))
{
    client.RegisterTool("echo", "old", new(), (JsonObject _) => JsonValue.Create("original"));
    var running = client.RunAsync("go");
    client.RegisterTool("echo", "new", new(), (JsonObject _) => JsonValue.Create("replacement"));
    Check((await running).Contains("original"));
    Check((await client.RunAsync("go")).Contains("replacement"));
    var received = new System.Collections.Concurrent.ConcurrentQueue<string>();
    client.OnText += delta => { if (delta == "a") Thread.Sleep(100); received.Enqueue(delta); };
    await client.ChatAsync("ordered");
    Check(string.Concat(received) == "abc");
}
await using (var client = new AgentPortClient("Test", processStartInfo: Fake()))
{
    var received = new System.Collections.Concurrent.ConcurrentQueue<string>();
    var started = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
    using var gate = new ManualResetEventSlim();
    using var cancel = new CancellationTokenSource();
    client.OnText += delta => { received.Enqueue(delta); started.TrySetResult(); gate.Wait(); };
    var chat = client.ChatAsync("queued", cancellationToken: cancel.Token);
    Task drained;
    try
    {
        await started.Task.WaitAsync(TimeSpan.FromSeconds(5));
        await client.GetSessionAsync().WaitAsync(TimeSpan.FromSeconds(5));
        drained = PendingCallbacks(client);
        cancel.Cancel();
        try { await chat.WaitAsync(TimeSpan.FromSeconds(5)); throw new Exception("Expected cancellation"); }
        catch (OperationCanceledException) { }
    }
    finally { gate.Set(); }
    await drained.WaitAsync(TimeSpan.FromSeconds(5));
    if (string.Concat(received) != "a") throw new Exception("Delivered after cancellation: " + string.Concat(received));
}
foreach (var text in new[] { "bad", "exit" })
{
    await using var client = new AgentPortClient("Test", processStartInfo: Fake());
    try { await client.ChatAsync(text); throw new Exception("Expected failure"); } catch (AgentPortException) { }
}
await using (var client = new AgentPortClient("Test", processStartInfo: Fake()))
{
    var path = Path.GetTempFileName();
    try
    {
        await File.WriteAllTextAsync(path, "{\"private-marker\": }");
        await client.ConfigureFileAsync(path);
        throw new Exception("Invalid config accepted");
    }
    catch (AgentPortException error) { Check(error.Message == "invalid_params"); }
    finally { File.Delete(path); }
    Check((await client.ConfigureAsync(new() { ["provider"] = "chatgpt" }))!["provider"]!.GetValue<string>() == "chatgpt");
    Check((await client.ListToolsAsync())!.AsArray().Count == 0);
    await client.RememberAsync("sample", "stored"); Check(await client.RecallAsync("sample") == "stored"); await client.ForgetAsync("sample");
    Check(!(await client.CallToolAsync("sample.echo", new()))!.GetValue<bool>());
    JsonObject? approvalIdentity = null;
    client.OnApproval((JsonObject p) => { approvalIdentity = p.DeepClone().AsObject(); return false; });
    Check(!(await client.CallToolAsync("sample.echo", new()))!.GetValue<bool>());
    Check(approvalIdentity?["callId"]?.GetValue<string>() == "member-call-1" && approvalIdentity?["agent"]?.GetValue<string>() == "analyst");
    client.OnApproval((JsonObject p) => p["server"]!.GetValue<string>() == "sample");
    Check((await client.CallToolAsync("sample.echo", new()))!.GetValue<bool>());
    client.OnApproval((Func<JsonObject, bool>)(_ => throw new Exception("secret")));
    Check(!(await client.CallToolAsync("sample.echo", new()))!.GetValue<bool>());
    Check(await client.ChatAsync("memory", memoryKeys: new[] { "sample" }) == "memory");
}
await using (var client = new AgentPortClient("Test", processStartInfo: Fake()))
{
    var events = new List<int>();
    client.OnEvent += e => { Thread.Sleep(2); events.Add(e["seq"]!.GetValue<int>()); };
    try { await client.RunAsync("agent-test", maxToolRounds: 20, maxToolCalls: 64, persist: true); throw new Exception("Expected paused"); }
    catch (AgentPortException e) { Check(e.Code == "paused" && e.ErrorData!["runId"]!.GetValue<string>() == "r1"); }
    Check(events.SequenceEqual(new[] { 1, 2, 3 }));
    try { await client.ResumeAsync("r1"); throw new Exception("Expected paused"); } catch (AgentPortException e) { Check(e.Code == "paused"); }
    Check(events.SequenceEqual(new[] { 1, 2, 3, 1, 2, 3 }));
    Check((await client.PauseAsync("r1"))!["runId"]!.GetValue<string>() == "r1");
    await client.CancelAsync("r1"); await client.GetRunAsync("r1"); await client.DeleteRunAsync("r1");
    Check((await client.ListRunsAsync())!.AsArray().Count == 0);
    Check((await client.ResolveRunAsync("r1", "c1", JsonValue.Create("receipt")))!["result"]!.GetValue<string>() == "receipt");
}
await using (var client = new AgentPortClient("Test", processStartInfo: Fake()))
{
    Check(await client.GetUsageAsync() == null);
    Check(await client.SaveChatAsync("saved") == null);
    Check(await client.RestoreChatAsync("saved") == null);
    Check(await client.DeleteChatAsync("saved") == null);
    Check((await client.ListChatsAsync())![0]!["turns"]!.GetValue<int>() == 2);
    var p = JsonNode.Parse(await client.ChatAsync("effort-echo", maxTokens: 1000000000, contextWindowTokens: 256, autoCompact: false))!;
    Check(p["maxTokens"]!.GetValue<int>() == 1000000000 && !p["autoCompact"]!.GetValue<bool>());
    p = JsonNode.Parse(await client.RunAsync("effort-echo", maxTokens: 123, autoCompact: true))!;
    Check(p["maxTokens"]!.GetValue<int>() == 123 && p["autoCompact"]!.GetValue<bool>());
    foreach (var value in new[] { 0, 1000000001 })
        try { await client.ChatAsync("effort-echo", maxTokens: value); throw new Exception("Expected invalid_params"); } catch (AgentPortException e) { Check(e.Code == "invalid_params"); }
    foreach (var value in new[] { 255, 100000001 })
        try { await client.ResumeAsync("r1", contextWindowTokens: value); throw new Exception("Expected invalid_params"); } catch (AgentPortException e) { Check(e.Code == "invalid_params"); }
    try { await client.SaveChatAsync("bad/id"); throw new Exception("Expected invalid_params"); } catch (AgentPortException e) { Check(e.Code == "invalid_params"); }
}
await using (var client = new AgentPortClient("Test", profile: "legacy", processStartInfo: Fake()))
{
    foreach (var call in new Func<Task>[] {
        async () => { await client.ChatAsync("x", autoCompact: false); },
        async () => { await client.RunAsync("x", maxTokens: 1); },
        async () => { await client.ResumeAsync("r1", contextWindowTokens: 256); },
        async () => { await client.GetUsageAsync(); } })
        try { await call(); throw new Exception("Expected unsupported_token_usage"); } catch (AgentPortException e) { Check(e.Code == "unsupported_token_usage"); }
    foreach (var call in new Func<Task>[] {
        async () => { await client.SaveChatAsync("valid-id"); }, async () => { await client.RestoreChatAsync("valid-id"); },
        async () => { await client.DeleteChatAsync("valid-id"); }, async () => { await client.ListChatsAsync(); } })
        try { await call(); throw new Exception("Expected unsupported_chat_storage"); } catch (AgentPortException e) { Check(e.Code == "unsupported_chat_storage"); }
}

await using (var modern = new AgentPortClient("Test", Fake()))
{
    var image = new byte[] {137,80,78,71,13,10,26,10}; var streamed = new List<string>(); var events = new List<JsonObject>();
    modern.OnText += streamed.Add; modern.OnEvent += events.Add;
    var visual = await modern.InspectImageAsync(image, "describe", detail: "high", maxTokens: 50);
    Check(visual!["image"]!.GetValue<string>() == Convert.ToBase64String(image) && visual["mimeType"]!.GetValue<string>() == "image/png");
    Check((await modern.SearchWebAsync("research"))!["webSearch"]!.GetValue<string>() == "required");
    var session = await modern.CreateAgentSessionAsync("test"); Check(session!["persist"]!.GetValue<bool>() == false && session["allowedTools"]!.AsArray().Count == 0);
    Check((await modern.ListAgentSessionsAsync())!.AsArray().Count == 0);
    Check((await modern.GetAgentSessionAsync("s1"))!["sessionId"]!.GetValue<string>() == "s1");
    await modern.OpenAgentSessionAsync("s1"); await modern.CloseAgentSessionAsync("s1"); await modern.DeleteAgentSessionAsync("s1");
    Check((await modern.UpdateAgentSessionAsync("s1", 4, new() {["summary"]="safe"}))!["expectedRevision"]!.GetValue<int>() == 4);
    modern.RegisterTool("echo", "Echo", new() { ["type"] = "object" }, p => Task.FromResult<JsonNode?>(p.DeepClone()));
    var turn = await modern.SendAgentTurnAsync("s1", "t1", 4, "test", new() {["observations"]=new JsonArray("note")});
    Check((await modern.SendAgentTurnAsync("s1", "t2", 4, "tool-test"))!["toolResult"]!["value"]!.GetValue<string>() == "ok");
    Check(turn!["webSearch"]!.GetValue<string>() == "off" && turn["tools"]![0]!["name"]!.GetValue<string>() == "echo");
    Check((await modern.ResumeAgentTurnAsync("s1", "t1", new() {["maxTokens"]=50}))!["maxTokens"]!.GetValue<int>() == 50);
    await modern.CancelAgentTurnAsync("s1","t1"); await modern.PauseAgentTurnAsync("s1","t1"); await modern.GetAgentTurnAsync("s1","t1");
    Check((await modern.ResolveAgentTurnAsync("s1","t1","c1",JsonValue.Create(true)))!["result"]!.GetValue<bool>());
    Check(streamed.Contains("new-text") && events.Count > 0);
    try { await modern.ResumeAgentTurnAsync("s1","t1",new() {["model"]="changed"}); throw new Exception("Expected invalid options"); } catch (AgentPortException e) { Check(e.Code == "invalid_params"); }
    try { await modern.InspectImageAsync(new byte[2*1024*1024+1],"x"); throw new Exception("Expected image limit"); } catch (AgentPortException e) { Check(e.Code == "invalid_params"); }
    try { await modern.InspectImageAsync(image,new string('x',8*1024*1024)); throw new Exception("Expected frame limit"); } catch (AgentPortException e) { Check(e.Code == "message_too_large"); }
    using var cancel = new CancellationTokenSource(100);
    try { await modern.SearchWebAsync("wait", cancellationToken:cancel.Token); throw new Exception("Expected cancel"); } catch (OperationCanceledException) { }
    Check((await modern.SearchWebAsync("next"))!["text"]!.GetValue<string>() == "next");
}
await using (var old = new AgentPortClient("Test", Fake(), "legacy"))
{
    try { await old.InspectImageAsync(new byte[] {255,216,255},"x"); throw new Exception("Expected unsupported"); } catch (AgentPortException e) { Check(e.Code == "unsupported_vision"); }
    try { await old.SearchWebAsync("x"); throw new Exception("Expected unsupported"); } catch (AgentPortException e) { Check(e.Code == "unsupported_web_search"); }
    try { await old.CreateAgentSessionAsync("x"); throw new Exception("Expected unsupported"); } catch (AgentPortException e) { Check(e.Code == "unsupported_agent_sessions"); }
}

await using (var noSearch = new AgentPortClient("Test", Fake(), "no-search"))
{
    Check((await noSearch.SendAgentTurnAsync("s1","t1",0,"safe"))!["webSearch"]!.GetValue<string>() == "off");
    try { await noSearch.SendAgentTurnAsync("s1","t1",0,"safe",new() {["webSearch"]="required"}); throw new Exception("Expected unsupported search"); } catch (AgentPortException e) { Check(e.Code == "unsupported_web_search"); }
    Check((await noSearch.CreateAgentSessionAsync("persist", persist:true))!["persist"]!.GetValue<bool>());
}
await using (var truthy = new AgentPortClient("Test", Fake(), "truthy"))
{
    try { await truthy.InspectImageAsync(new byte[] {255,216,255},"safe"); throw new Exception("Expected exact capability"); } catch (AgentPortException e) { Check(e.Code == "unsupported_vision"); }
}

foreach(var mode in new[]{"terminal","cancel","drain-cancel","error-cancel"}) {
    await using var lifetime=new AgentPortClient("Test",Fake());
    using var entered=new ManualResetEventSlim();using var release=new ManualResetEventSlim();using var cancelLifetime=new CancellationTokenSource();
    var seen=new List<int>();int lateText=0,staleTools=0,staleApprovals=0;
    lifetime.OnEvent+=e=>{seen.Add(e["seq"]!.GetValue<int>());if(e["seq"]!.GetValue<int>()==1){entered.Set();release.Wait();}};
    lifetime.OnText+=_=>Interlocked.Increment(ref lateText);
    lifetime.OnApproval(p=>{Interlocked.Increment(ref staleApprovals);return true;});
    lifetime.RegisterTool("echo","Echo",new(),p=>{Interlocked.Increment(ref staleTools);return (JsonNode?)null;});
    var action = mode switch { "drain-cancel" => "terminal", "error-cancel" => "error", _ => mode };
    var task = lifetime.RunAsync("callback-" + action, cancellationToken: cancelLifetime.Token);
    Task drained;
    try
    {
        Check(entered.Wait(TimeSpan.FromSeconds(5)));
        await lifetime.GetSessionAsync().WaitAsync(TimeSpan.FromSeconds(5));
        drained = PendingCallbacks(lifetime);
        if (mode != "terminal")
        {
            cancelLifetime.Cancel();
            try { await task.WaitAsync(TimeSpan.FromSeconds(5)); throw new Exception("Expected cancel"); }
            catch (OperationCanceledException) { }
        }
    }
    finally { release.Set(); }
    await drained.WaitAsync(TimeSpan.FromSeconds(5));
    if (mode == "terminal") Check(await task == "done");
    await lifetime.GetSessionAsync();Check(seen.SequenceEqual(mode=="terminal"?new[]{1,2}:new[]{1}));Check(lateText==0&&staleTools==0&&staleApprovals==0);
}
// Block the serialized writer after approval and tool execution, then cancel.
// No positive reply may overtake the cancellation notification in the pipe.
await using (var client = new AgentPortClient("Test", Fake()))
{
    using var cancel = new CancellationTokenSource();
    var ready = new TaskCompletionSource<long>(TaskCreationOptions.RunContinuationsAsynchronously);
    client.OnEvent += e => ready.TrySetResult(e["requestId"]!.GetValue<long>());
    int handled = 0;
    client.OnApproval(_ => { handled++; return true; });
    client.RegisterTool("echo", "Echo", new(), _ => { handled++; return JsonValue.Create("ok"); });
    var operation = client.RunAsync("callback-cancel", cancellationToken: cancel.Token);
    var id = await ready.Task.WaitAsync(TimeSpan.FromSeconds(5));
    const System.Reflection.BindingFlags flags = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic;
    var type = typeof(AgentPortClient);
    var writer = (SemaphoreSlim)type.GetField("writeLock", flags)!.GetValue(client)!;
    Task Reply(string method, string key)
    {
        var frame = new JsonObject { ["id"] = key, ["params"] = new JsonObject {
            ["requestId"] = id, ["server"] = "fixture", ["name"] = "echo",
            ["provider"] = "chatgpt", ["arguments"] = new JsonObject() } };
        return (Task)type.GetMethod(method, flags)!.Invoke(client, new object[] { frame })!;
    }
    await writer.WaitAsync();
    Task approval, tool;
    try
    {
        approval = Reply("HandleApprovalAsync", "held-approval");
        tool = Reply("HandleToolAsync", "held-tool");
        Check(handled == 2 && !approval.IsCompleted && !tool.IsCompleted);
        cancel.Cancel();
    }
    finally { writer.Release(); }
    try { await operation.WaitAsync(TimeSpan.FromSeconds(5)); throw new Exception("Expected cancellation"); }
    catch (OperationCanceledException) { }
    await Task.WhenAll(approval, tool).WaitAsync(TimeSpan.FromSeconds(5));
    var state = await client.GetSessionAsync().WaitAsync(TimeSpan.FromSeconds(5));
    if (state?["staleWrites"] != null) throw new Exception("Reverse replies sent after cancellation");
}
Console.WriteLine("All synthetic SDK checks passed.");
