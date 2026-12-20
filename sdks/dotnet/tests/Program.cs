using System.Diagnostics;
using System.Text.Json.Nodes;
using AgentPort;

// This executable is both the test harness and its synthetic subprocess.
if (args.Contains("--fake"))
{
    while (Console.ReadLine() is { } line)
    {
        var f = JsonNode.Parse(line)!;
        JsonNode? result = null;
        switch (f["method"]?.GetValue<string>())
        {
            case "initialize": result = new JsonObject { ["protocol"] = 1, ["version"] = "0.3.1" }; break;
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
                Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["id"] = "approval-1", ["method"] = "approve", ["params"] = new JsonObject { ["requestId"] = f["id"]!.DeepClone(), ["server"] = "sample", ["name"] = f["params"]!["name"]!.DeepClone(), ["arguments"] = new JsonObject(), ["provider"] = "chatgpt" } }.ToJsonString());
                result = JsonNode.Parse(Console.ReadLine()!)!["result"]!.DeepClone(); break;
            case "run":
                Console.WriteLine(new JsonObject { ["jsonrpc"] = "2.0", ["id"] = "tool-1", ["method"] = "tool", ["params"] = new JsonObject { ["requestId"] = f["id"]!.DeepClone(), ["name"] = "echo", ["arguments"] = new JsonObject { ["value"] = "ok" }, ["callId"] = "one", ["round"] = 1 } }.ToJsonString());
                result = JsonValue.Create(Console.ReadLine()); break;
            case "cancel": continue;
        }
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
void Check(bool ok) { if (!ok) throw new Exception("Assertion failed"); }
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
    client.OnText += delta => { received.Enqueue(delta); started.TrySetResult(); gate.Wait(5000); };
    var chat = client.ChatAsync("queued", cancellationToken: cancel.Token);
    await started.Task.WaitAsync(TimeSpan.FromSeconds(5));
    cancel.Cancel();
    try { await chat; throw new Exception("Expected cancellation"); } catch (OperationCanceledException) { }
    gate.Set();
    await Task.Delay(150);
    Check(string.Concat(received) == "a");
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
    client.OnApproval((JsonObject p) => p["server"]!.GetValue<string>() == "sample");
    Check((await client.CallToolAsync("sample.echo", new()))!.GetValue<bool>());
    client.OnApproval((Func<JsonObject, bool>)(_ => throw new Exception("secret")));
    Check(!(await client.CallToolAsync("sample.echo", new()))!.GetValue<bool>());
    Check(await client.ChatAsync("memory", memoryKeys: new[] { "sample" }) == "memory");
}
Console.WriteLine("All synthetic SDK checks passed.");
