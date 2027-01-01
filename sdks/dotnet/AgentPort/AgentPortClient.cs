using System.Collections.Concurrent;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

[assembly: System.Runtime.CompilerServices.InternalsVisibleTo("Tests")]
namespace AgentPort;

public sealed class AgentPortException(string code, JsonNode? errorData = null) : Exception(code)
{
    public AgentPortException(string code) : this(code, null) { }
    public string Code { get; } = code;
    public JsonNode? ErrorData { get; } = errorData?.DeepClone();
}

/// <summary>A specialist in a deterministic team stage. Omitted model inherits the coordinator.</summary>
public sealed record TeamAgent(string Name, string Instructions, string? Model = null, string? ReasoningEffort = null)
{
    public IReadOnlyList<string>? Tools { get; init; }
    public TeamBudget? Budget { get; init; }
}
/// <summary>Optional positive per-member limits, bounded by the shared run ceilings.</summary>
public sealed record TeamBudget
{
    public int? MaxModelCalls { get; init; }
    public int? MaxToolCalls { get; init; }
    public int? MaxToolRounds { get; init; }
    public int? MaxTokens { get; init; }
    public int? MaxContextBytes { get; init; }
    public int? MaxToolResultBytes { get; init; }
}
/// <summary>One to eight sequential stages, each containing one or two concurrent specialists.</summary>
public sealed record AgentTeam(IReadOnlyList<IReadOnlyList<TeamAgent>> Stages)
{
    public int? MaxDepth { get; init; }
    public int? MaxRepeatedCalls { get; init; }
}

public sealed class AgentPortClient : IAsyncDisposable
{
    const int Limit = 8 * 1024 * 1024;
    readonly string appName, profile;
    readonly ProcessStartInfo startInfo;
    readonly SemaphoreSlim startLock = new(1), writeLock = new(1);
    sealed class Pending : TaskCompletionSource<JsonNode?>
    {
        readonly CancellationToken token;
        volatile bool finished, discard;
        public Pending(CancellationToken token) : base(TaskCreationOptions.RunContinuationsAsynchronously) => this.token = token;
        // WaitAsync can complete the request inline before other cancellation
        // callbacks run. Check the token itself even after removal from pending.
        bool Cancelled => discard || token.IsCancellationRequested;
        public bool Active => !finished && !Cancelled;
        public void Finish(bool discardQueued = false)
        {
            if (discardQueued) discard = true;
            finished = true;
        }
        public Task Text { get; private set; } = System.Threading.Tasks.Task.CompletedTask;
        // Only the RPC reader appends. Consumer code never blocks that reader.
        public void Append<T>(Action<T> handler, T delta)
        {
            if (!Active) return;
            var previous = Text;
            Text = System.Threading.Tasks.Task.Run(async () => {
                await previous.ConfigureAwait(false);
                if (Cancelled) return;
                try { handler(delta); } catch { }
            });
        }
    }
    readonly ConcurrentDictionary<long, Pending> pending = new();
    readonly ConcurrentDictionary<string, (JsonObject Schema, Func<JsonObject, Task<JsonNode?>> Handler)> tools = new();
    readonly ConcurrentDictionary<Task, byte> handlers = new();
    readonly ConcurrentDictionary<long, Dictionary<string, (JsonObject Schema, Func<JsonObject, Task<JsonNode?>> Handler)>> runs = new();
    Process? process;
    Task? reader;
    long nextId;
    volatile bool closed;
    bool reasoningEffortSupported;
    JsonObject capabilities = new();
    readonly object disposalLock = new();
    Task? disposalTask;
    public event Action<string>? OnText;
    public event Action<JsonObject>? OnEvent;
    Func<JsonObject, Task<bool>>? approval;
    readonly ConcurrentDictionary<long, Func<JsonObject, Task<bool>>> approvals = new();
    public void OnApproval(Func<JsonObject, Task<bool>> handler) => approval = handler;
    public void OnApproval(Func<JsonObject, bool> handler) => approval = p => Task.FromResult(handler(p));

    public AgentPortClient(string appName, string profile = "default")
        : this(appName, new ProcessStartInfo(FindCore()), profile) { }
    internal AgentPortClient(string appName, ProcessStartInfo processStartInfo, string profile = "default")
    {
        this.appName = appName; this.profile = profile;
        startInfo = processStartInfo;
        startInfo.UseShellExecute = false; startInfo.RedirectStandardInput = true;
        startInfo.RedirectStandardOutput = true; startInfo.RedirectStandardError = true;
        startInfo.CreateNoWindow = true;
        startInfo.StandardInputEncoding = new UTF8Encoding(false);
    }
    static string FindCore()
    {
        if (!(OperatingSystem.IsWindows() || OperatingSystem.IsMacOS() || OperatingSystem.IsLinux())) throw new PlatformNotSupportedException();
        if (RuntimeInformation.ProcessArchitecture is not (Architecture.X64 or Architecture.Arm64)) throw new PlatformNotSupportedException();
        if (OperatingSystem.IsWindows() && RuntimeInformation.ProcessArchitecture != Architecture.X64 || OperatingSystem.IsMacOS() && RuntimeInformation.ProcessArchitecture != Architecture.Arm64) throw new PlatformNotSupportedException();
        var os = OperatingSystem.IsWindows() ? "win" : OperatingSystem.IsMacOS() ? "osx" : "linux";
        var arch = RuntimeInformation.ProcessArchitecture == Architecture.Arm64 ? "arm64" : "x64";
        var name = OperatingSystem.IsWindows() ? "agentport-core.exe" : "agentport-core";
        var root = Path.GetDirectoryName(typeof(AgentPortClient).Assembly.Location)!;
        var path = Path.Combine(root, "runtimes", $"{os}-{arch}", "native", name);
        if (!File.Exists(path)) path = Path.Combine(root, name);
        if (!File.Exists(path)) throw new AgentPortException("core_unavailable");
        if (!OperatingSystem.IsWindows())
        {
            var mode = File.GetUnixFileMode(path);
            if ((mode & UnixFileMode.UserExecute) == 0) File.SetUnixFileMode(path, mode | UnixFileMode.UserExecute);
        }
        return path;
    }
    async Task StartAsync(CancellationToken cancellationToken)
    {
        await startLock.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            if (closed) throw new AgentPortException("client_closed");
            if (process != null) return;
            process = Process.Start(startInfo) ?? throw new AgentPortException("core_unavailable");
            process.ErrorDataReceived += (_, _) => { }; process.BeginErrorReadLine();
            reader = ReadAsync();
            if (closed) throw new AgentPortException("client_closed");
            var result = await RequestAsync("initialize", new() { ["protocol"] = 1, ["agentEvents"] = true, ["appName"] = appName, ["profile"] = profile }, cancellationToken, false).ConfigureAwait(false);
            capabilities = result?["capabilities"] as JsonObject ?? new();
            reasoningEffortSupported = result?["capabilities"]?["reasoningEffort"]?.ToJsonString() == "true";
            if (result?["protocol"]?.GetValue<int>() != 1) throw new AgentPortException("protocol_error");
        }
        catch { closed = true; try { process?.Kill(true); } catch { } throw; }
        finally { startLock.Release(); }
    }
    async Task SendAsync(JsonObject frame, CancellationToken beforeWrite = default, Pending? replyTo = null)
    {
        if (closed) throw new AgentPortException("client_closed");
        var data = Encoding.UTF8.GetBytes(frame.ToJsonString(new JsonSerializerOptions { WriteIndented = false }) + "\n");
        if (data.Length > Limit) throw new AgentPortException("message_too_large");
        await writeLock.WaitAsync(beforeWrite).ConfigureAwait(false);
        try
        {
            // The owner may have settled while a reverse reply waited for the
            // writer. Recheck here, before committing any bytes to the pipe.
            if (replyTo != null && !replyTo.Active) return;
            beforeWrite.ThrowIfCancellationRequested();
            await process!.StandardInput.BaseStream.WriteAsync(data).ConfigureAwait(false);
            await process.StandardInput.BaseStream.FlushAsync().ConfigureAwait(false);
        }
        finally { writeLock.Release(); }
    }
    async Task<JsonNode?> RequestAsync(string method, JsonObject? parameters = null, CancellationToken cancellationToken = default, bool start = true)
    {
        var approvalSnapshot = method is "run" or "resumeRun" or "sendAgentTurn" or "resumeAgentTurn" or "callTool" ? approval : null;
        var snapshot = method is "run" or "resumeRun" or "sendAgentTurn" or "resumeAgentTurn" ? tools.ToDictionary(t => t.Key, t => t.Value) : null;
        if (snapshot != null)
            parameters!["tools"] = new JsonArray(snapshot.Values.Select(t => (JsonNode)t.Schema.DeepClone()).ToArray());
        if (start) await StartAsync(cancellationToken).ConfigureAwait(false);
        cancellationToken.ThrowIfCancellationRequested();
        if (method == "getActivity" && capabilities["activity"]?.ToJsonString() != "true") throw new AgentPortException("unsupported_activity");
        var feature = method == "inspectImage" ? "vision" : method == "searchWeb" ? "webSearch" : method.EndsWith("AgentSession", StringComparison.Ordinal) || method.EndsWith("AgentSessions", StringComparison.Ordinal) || method.EndsWith("AgentTurn", StringComparison.Ordinal) ? "agentSessions" : null;
        if (feature != null && capabilities[feature]?.ToJsonString() != "true") throw new AgentPortException(feature == "vision" ? "unsupported_vision" : feature == "webSearch" ? "unsupported_web_search" : "unsupported_agent_sessions");
        if (method == "createAgentSession" && parameters?["reasoningEffort"] is JsonNode effort && (!reasoningEffortSupported || effort.GetValue<string>() == "persistent" || effort.GetValue<string>() == "ultra" && capabilities["ultra"]?.ToJsonString() != "true")) throw new AgentPortException("unsupported_reasoning_effort");
        if (parameters?["webSearch"] is JsonNode search && search.GetValue<string>() != "off" && capabilities["webSearch"]?.ToJsonString() != "true") throw new AgentPortException("unsupported_web_search");
        if (method == "run" && parameters?.ContainsKey("team") == true && capabilities["agentTeams"]?.ToJsonString() != "true") throw new AgentPortException("unsupported_agent_teams");
        if (method == "run" && parameters?["team"] is JsonObject team && capabilities["agentTeamControls"]?.ToJsonString() != "true" &&
            (team.ContainsKey("maxDepth") || team.ContainsKey("maxRepeatedCalls") || team["stages"] is JsonArray stages && stages.OfType<JsonArray>().SelectMany(stage => stage).OfType<JsonObject>().Any(member => member.ContainsKey("tools") || member.ContainsKey("budget")))) throw new AgentPortException("unsupported_team_controls");
        if (method is "chat" or "run" && parameters?.ContainsKey("reasoningEffort") == true)
        {
            if (parameters["model"] is not JsonValue modelValue || !modelValue.TryGetValue<string>(out _)) throw new AgentPortException("invalid_params");
            if (!reasoningEffortSupported || parameters["reasoningEffort"]?.GetValue<string>() == "persistent" || parameters["reasoningEffort"]?.GetValue<string>() == "ultra" && capabilities["ultra"]?.ToJsonString() != "true") throw new AgentPortException("unsupported_reasoning_effort");
        }
        if (method is "chat" or "run" or "resumeRun" or "inspectImage" or "searchWeb" or "sendAgentTurn" or "resumeAgentTurn")
        {
            foreach (var (key, low, high) in new[] { ("maxTokens", 1, 1000000000), ("contextWindowTokens", 256, 100000000), ("timeoutMs", 1, 86400000), ("modelTimeoutMs", 1, 86400000), ("maxToolRounds", 1, 512), ("maxToolCalls", 1, 512), ("maxStagnantRounds", 0, 512) })
                if (parameters?[key] is JsonNode value && (value.GetValue<int>() < low || value.GetValue<int>() > high)) throw new AgentPortException("invalid_params");
            if (capabilities["longRuns"]?.ToJsonString() != "true" && (parameters!.ContainsKey("modelTimeoutMs") || parameters.ContainsKey("maxStagnantRounds") || parameters["timeoutMs"]?.GetValue<int>() > 600000 || parameters["maxToolRounds"]?.GetValue<int>() > 20 || parameters["maxToolCalls"]?.GetValue<int>() > 64)) throw new AgentPortException("unsupported");
        }
        if ((method is "chat" or "run" or "resumeRun" or "inspectImage" or "searchWeb" or "sendAgentTurn" or "resumeAgentTurn") && new[] { "maxTokens", "contextWindowTokens", "autoCompact" }.Any(k => parameters?.ContainsKey(k) == true) || method == "getUsage")
            if (capabilities["tokenUsage"]?.ToJsonString() != "true") throw new AgentPortException("unsupported_token_usage");
        if (method is "saveChat" or "restoreChat" or "deleteChat" or "listChats")
        {
            if (method != "listChats" && (parameters?["chatId"]?.GetValue<string>() is not string chatId || !System.Text.RegularExpressions.Regex.IsMatch(chatId, @"\A[A-Za-z0-9_-]{1,64}\z"))) throw new AgentPortException("invalid_params");
            if (capabilities["chatStorage"]?.ToJsonString() != "true") throw new AgentPortException("unsupported_chat_storage");
        }
        var id = Interlocked.Increment(ref nextId);
        var source = new Pending(cancellationToken);
        pending[id] = source;
        if (approvalSnapshot != null) approvals[id] = approvalSnapshot;
        if (snapshot != null) runs[id] = snapshot;
        try
        {
            await SendAsync(new() { ["jsonrpc"] = "2.0", ["id"] = id, ["method"] = method, ["params"] = parameters ?? new() }, cancellationToken).ConfigureAwait(false);
            try
            {
                try { return await source.Task.WaitAsync(cancellationToken).ConfigureAwait(false); }
                finally
                {
                    // Drain in order on success and RPC error, but never block
                    // local cancellation on an application-owned callback.
                    await source.Text.WaitAsync(cancellationToken).ConfigureAwait(false);
                }
            }
            catch (OperationCanceledException) when (cancellationToken.IsCancellationRequested)
            {
                source.Finish(discardQueued: true);
                await SendAsync(new() { ["jsonrpc"] = "2.0", ["method"] = "cancel", ["params"] = new JsonObject { ["id"] = id } }).ConfigureAwait(false);
                throw;
            }
        }
        finally
        {
            source.Finish();
            approvals.TryRemove(id, out _);
            pending.TryRemove(id, out _);
            runs.TryRemove(id, out _);
        }
    }
    void Spawn(Func<Task> action)
    {
        var task = Task.Run(async () => { try { await action().ConfigureAwait(false); } catch { } });
        handlers[task] = 0;
        _ = task.ContinueWith(t => { handlers.TryRemove(t, out _); }, TaskScheduler.Default);
    }
    async Task ReadAsync()
    {
        try
        {
            var stream = process!.StandardOutput.BaseStream;
            var buffer = new byte[8192]; using var line = new MemoryStream();
            while (true)
            {
                var count = await stream.ReadAsync(buffer).ConfigureAwait(false);
                if (count == 0) break;
                for (int i = 0; i < count; i++)
                {
                    if (line.Length >= Limit) throw new AgentPortException("protocol_error");
                    if (buffer[i] != 10) { line.WriteByte(buffer[i]); continue; }
                    var frame = JsonNode.Parse(new UTF8Encoding(false, true).GetString(line.ToArray()))!.AsObject(); line.SetLength(0);
                    if (frame["jsonrpc"]?.GetValue<string>() != "2.0") throw new AgentPortException("protocol_error");
                    var method = frame["method"]?.GetValue<string>();
                    if (method == "approve" && frame["id"] is JsonValue approvalId && approvalId.TryGetValue<string>(out _)) Spawn(() => HandleApprovalAsync(frame));
                    else if (method == "tool" && frame["id"] is JsonValue toolId && toolId.TryGetValue<string>(out _)) Spawn(() => HandleToolAsync(frame));
                    else if (method == "event")
                    {
                        var p = frame["params"]!.AsObject();
                        if (OnEvent is { } handler && pending.TryGetValue(p["requestId"]!.GetValue<long>(), out var request) && request.Active)
                            request.Append(handler, (JsonObject)p.DeepClone());
                    }
                    else if (method == "text")
                    {
                        var requestId = frame["params"]!["requestId"]!.GetValue<long>();
                        if (OnText is { } handler && pending.TryGetValue(requestId, out var request) && request.Active)
                            request.Append(handler, frame["params"]!["delta"]!.GetValue<string>());
                    }
                    else if (frame["id"] is JsonValue value && value.TryGetValue<long>(out var id))
                    {
                        if (pending.TryGetValue(id, out var source) && source.Active)
                        {
                            source.Finish();
                            if (frame["error"] != null) source.TrySetException(new AgentPortException(frame["error"]?["data"]?["code"]?.GetValue<string>() ?? "core_error", frame["error"]?["data"]));
                            else if (frame.ContainsKey("result")) source.TrySetResult(frame["result"]?.DeepClone());
                            else throw new AgentPortException("protocol_error");
                        }
                    }
                    else throw new AgentPortException("protocol_error");
                }
            }
        }
        catch { }
        finally
        {
            closed = true;
            foreach (var source in pending.Values) { source.Finish(discardQueued: true); source.TrySetException(new AgentPortException("core_unavailable")); }
            try { process?.Kill(true); } catch { }
        }
    }
    async Task HandleApprovalAsync(JsonObject frame)
    {
        bool allowed = false;
        try {
            var p = frame["params"]!.AsObject(); var id = p["requestId"]!.GetValue<long>();
            if (pending.TryGetValue(id, out var source) && source.Active && !source.Task.IsCompleted && approvals.TryGetValue(id, out var handler)
                && p["server"] is JsonValue && p["name"] is JsonValue && p["provider"] is JsonValue && p["arguments"] is JsonObject) {
                _ = p["server"]!.GetValue<string>(); _ = p["name"]!.GetValue<string>(); _ = p["provider"]!.GetValue<string>();
                allowed = await handler((JsonObject)p.DeepClone()).ConfigureAwait(false) && source.Active && !source.Task.IsCompleted && !closed;
            }
        } catch { }
        if (!pending.TryGetValue(frame["params"]!["requestId"]!.GetValue<long>(), out var active) || !active.Active) return;
        await SendAsync(new() { ["jsonrpc"] = "2.0", ["id"] = frame["id"]!.DeepClone(), ["result"] = allowed }, replyTo: active).ConfigureAwait(false);
    }
    public Task<JsonNode?> ConfigureAsync(JsonObject config, CancellationToken cancellationToken = default) => RequestAsync("configure", (JsonObject)config.DeepClone(), cancellationToken);
    public async Task<JsonNode?> ConfigureFileAsync(string path, CancellationToken cancellationToken = default)
    {
        await using var file = File.OpenRead(path);
        var buffer = new byte[Limit + 1]; int size = 0, count;
        while (size < buffer.Length && (count = await file.ReadAsync(buffer.AsMemory(size), cancellationToken).ConfigureAwait(false)) > 0) size += count;
        if (size > Limit) throw new AgentPortException("message_too_large");
        JsonObject config;
        try
        {
            var offset = size >= 3 && buffer[0] == 0xef && buffer[1] == 0xbb && buffer[2] == 0xbf ? 3 : 0;
            config = JsonNode.Parse(buffer.AsSpan(offset, size - offset)) as JsonObject
                ?? throw new AgentPortException("invalid_params");
        }
        catch (JsonException) { throw new AgentPortException("invalid_params"); }
        return await ConfigureAsync(config, cancellationToken).ConfigureAwait(false);
    }
    /// <summary>Snapshot of this Core's activity, independent of host callback completion.</summary>
    public Task<JsonNode?> GetActivityAsync(CancellationToken cancellationToken = default) => RequestAsync("getActivity", cancellationToken: cancellationToken);
    public Task<JsonNode?> ListToolsAsync(CancellationToken cancellationToken = default) => RequestAsync("listTools", cancellationToken: cancellationToken);
    public Task<JsonNode?> CallToolAsync(string name, JsonObject arguments, CancellationToken cancellationToken = default) => RequestAsync("callTool", new() { ["name"] = name, ["arguments"] = arguments.DeepClone() }, cancellationToken);
    public Task<JsonNode?> RememberAsync(string key, string value, CancellationToken cancellationToken = default) => RequestAsync("remember", new() { ["key"] = key, ["value"] = value }, cancellationToken);
    public async Task<string?> RecallAsync(string key, CancellationToken cancellationToken = default) => (await RequestAsync("recall", new() { ["key"] = key }, cancellationToken).ConfigureAwait(false))?.GetValue<string>();
    public Task<JsonNode?> ForgetAsync(string key, CancellationToken cancellationToken = default) => RequestAsync("forget", new() { ["key"] = key }, cancellationToken);
    async Task HandleToolAsync(JsonObject frame)
    {
        var response = new JsonObject { ["jsonrpc"] = "2.0", ["id"] = frame["id"]!.DeepClone() };
        try
        {
            var p = frame["params"]!;
            if (!pending.TryGetValue(p["requestId"]!.GetValue<long>(), out var source) || !source.Active || source.Task.IsCompleted) return;
            var result = await runs[p["requestId"]!.GetValue<long>()][p["name"]!.GetValue<string>()].Handler(p["arguments"]!.AsObject()).ConfigureAwait(false);
            if (!source.Active) return;
            response["result"] = result?.DeepClone();
            if (Encoding.UTF8.GetByteCount(response.ToJsonString()) + 1 > Limit) throw new AgentPortException("message_too_large");
        }
        catch { response.Remove("result"); response["error"] = new JsonObject { ["code"] = -32000, ["message"] = "tool_failed" }; }
        if (!pending.TryGetValue(frame["params"]!["requestId"]!.GetValue<long>(), out var active) || !active.Active) return;
        await SendAsync(response, replyTo: active).ConfigureAwait(false);
    }
    public void RegisterTool(string name, string description, JsonObject parameters, Func<JsonObject, Task<JsonNode?>> handler) => tools[name] = (new() { ["name"] = name, ["description"] = description, ["parameters"] = parameters.DeepClone() }, handler);
    public void RegisterTool(string name, string description, JsonObject parameters, Func<JsonObject, JsonNode?> handler) => RegisterTool(name, description, parameters, args => Task.FromResult(handler(args)));
    public Task<JsonNode?> SignInAsync(CancellationToken cancellationToken = default) => RequestAsync("signIn", cancellationToken: cancellationToken);
    public Task<JsonNode?> GetSessionAsync(CancellationToken cancellationToken = default) => RequestAsync("getSession", cancellationToken: cancellationToken);
    public Task<JsonNode?> SignOutAsync(CancellationToken cancellationToken = default) => RequestAsync("signOut", cancellationToken: cancellationToken);
    public Task<JsonNode?> ListModelsAsync(CancellationToken cancellationToken = default) => RequestAsync("listModels", cancellationToken: cancellationToken);
    public Task<JsonNode?> ClearAsync(CancellationToken cancellationToken = default) => RequestAsync("clear", cancellationToken: cancellationToken);
    public Task<JsonNode?> ResumeAfterLimitAsync(CancellationToken cancellationToken = default) => RequestAsync("resumeAfterLimit", cancellationToken: cancellationToken);
    public Task<string> ChatAsync(string text, string? model, string? instructions, int? timeoutMs, CancellationToken cancellationToken, IReadOnlyList<string>? memoryKeys) => ConversationAsync("chat", text, model, instructions, timeoutMs, cancellationToken, memoryKeys);
    public Task<string> ChatAsync(string text, string? model, string? instructions, int? timeoutMs, CancellationToken cancellationToken, IReadOnlyList<string>? memoryKeys, string? reasoningEffort)
        => ConversationAsync("chat", text, model, instructions, timeoutMs, cancellationToken, memoryKeys, reasoningEffort == null ? null : new JsonObject { ["reasoningEffort"] = reasoningEffort });
    public Task<string> ChatAsync(string text, string? model, string? instructions, int? timeoutMs, CancellationToken cancellationToken, IReadOnlyList<string>? memoryKeys, string? reasoningEffort, int? modelTimeoutMs)
        => ConversationAsync("chat", text, model, instructions, timeoutMs, cancellationToken, memoryKeys, BudgetOptions(new JsonObject(), modelTimeoutMs, null), reasoningEffort);
    public Task<string> ChatAsync(string text, string? model = null, string? instructions = null, int? timeoutMs = null, CancellationToken cancellationToken = default, IReadOnlyList<string>? memoryKeys = null, string? reasoningEffort = null, int? modelTimeoutMs = null, int? maxTokens = null, int? contextWindowTokens = null, bool? autoCompact = null)
        => ConversationAsync("chat", text, model, instructions, timeoutMs, cancellationToken, memoryKeys, TokenOptions(BudgetOptions(new JsonObject(), modelTimeoutMs, null), maxTokens, contextWindowTokens, autoCompact), reasoningEffort);
    // Keep the 0.3.1 CLR signature for already compiled consumers.
    public Task<string> RunAsync(string text, string? model, string? instructions, int? timeoutMs, CancellationToken cancellationToken, IReadOnlyList<string>? memoryKeys)
        => ConversationAsync("run", text, model, instructions, timeoutMs, cancellationToken, memoryKeys);
    public Task<string> RunAsync(string text, string? model, string? instructions, int? timeoutMs, CancellationToken cancellationToken, IReadOnlyList<string>? memoryKeys, int? maxToolRounds, int? maxToolCalls, int? maxContextBytes, int? maxToolResultBytes, bool persist, bool compact, string? toolIdentity) => ConversationAsync("run", text, model, instructions, timeoutMs, cancellationToken, memoryKeys, AgentOptions(maxToolRounds, maxToolCalls, maxContextBytes, maxToolResultBytes, compact ? true : null, toolIdentity, persist));
    public Task<string> RunAsync(string text, string? model, string? instructions, int? timeoutMs, CancellationToken cancellationToken, IReadOnlyList<string>? memoryKeys, int? maxToolRounds, int? maxToolCalls, int? maxContextBytes, int? maxToolResultBytes, bool persist, bool compact, string? toolIdentity, string? reasoningEffort) => ConversationAsync("run", text, model, instructions, timeoutMs, cancellationToken, memoryKeys, AgentOptions(maxToolRounds, maxToolCalls, maxContextBytes, maxToolResultBytes, compact ? true : null, toolIdentity, persist), reasoningEffort);
    public Task<string> RunAsync(string text, string? model, string? instructions, int? timeoutMs, CancellationToken cancellationToken, IReadOnlyList<string>? memoryKeys, int? maxToolRounds, int? maxToolCalls, int? maxContextBytes, int? maxToolResultBytes, bool persist, bool compact, string? toolIdentity, string? reasoningEffort, int? modelTimeoutMs, int? maxStagnantRounds) => ConversationAsync("run", text, model, instructions, timeoutMs, cancellationToken, memoryKeys, BudgetOptions(AgentOptions(maxToolRounds, maxToolCalls, maxContextBytes, maxToolResultBytes, compact ? true : null, toolIdentity, persist), modelTimeoutMs, maxStagnantRounds), reasoningEffort);
    public Task<string> RunAsync(string text, string? model, string? instructions, int? timeoutMs, CancellationToken cancellationToken, IReadOnlyList<string>? memoryKeys, int? maxToolRounds, int? maxToolCalls, int? maxContextBytes, int? maxToolResultBytes, bool persist, bool compact, string? toolIdentity, string? reasoningEffort, int? modelTimeoutMs, int? maxStagnantRounds, int? maxTokens, int? contextWindowTokens, bool? autoCompact) => ConversationAsync("run", text, model, instructions, timeoutMs, cancellationToken, memoryKeys, TokenOptions(BudgetOptions(AgentOptions(maxToolRounds, maxToolCalls, maxContextBytes, maxToolResultBytes, compact ? true : null, toolIdentity, persist), modelTimeoutMs, maxStagnantRounds), maxTokens, contextWindowTokens, autoCompact), reasoningEffort);
    public Task<string> RunAsync(string text, string? model = null, string? instructions = null, int? timeoutMs = null, CancellationToken cancellationToken = default, IReadOnlyList<string>? memoryKeys = null, int? maxToolRounds = null, int? maxToolCalls = null, int? maxContextBytes = null, int? maxToolResultBytes = null, bool persist = false, bool compact = false, string? toolIdentity = null, string? reasoningEffort = null, int? modelTimeoutMs = null, int? maxStagnantRounds = null, int? maxTokens = null, int? contextWindowTokens = null, bool? autoCompact = null, AgentTeam? team = null) => ConversationAsync("run", text, model, instructions, timeoutMs, cancellationToken, memoryKeys, TeamOptions(team, TokenOptions(BudgetOptions(AgentOptions(maxToolRounds, maxToolCalls, maxContextBytes, maxToolResultBytes, compact ? true : null, toolIdentity, persist), modelTimeoutMs, maxStagnantRounds), maxTokens, contextWindowTokens, autoCompact)), reasoningEffort);
    static JsonObject TeamOptions(AgentTeam? team, JsonObject options)
    {
        if (team != null) options["team"] = JsonSerializer.SerializeToNode(team, new JsonSerializerOptions { PropertyNamingPolicy = JsonNamingPolicy.CamelCase, DefaultIgnoreCondition = System.Text.Json.Serialization.JsonIgnoreCondition.WhenWritingNull });
        return options;
    }
    async Task<string> ConversationAsync(string method, string text, string? model, string? instructions, int? timeoutMs, CancellationToken token, IReadOnlyList<string>? memoryKeys, JsonObject? options = null, string? reasoningEffort = null)
    {
        if (reasoningEffort != null) (options ??= new JsonObject())["reasoningEffort"] = reasoningEffort;
        var p = options ?? new JsonObject(); p["text"] = text;
        if (memoryKeys != null) p["memoryKeys"] = new JsonArray(memoryKeys.Select(k => (JsonNode?)JsonValue.Create(k)).ToArray());
        if (model != null) p["model"] = model; if (instructions != null) p["instructions"] = instructions; if (timeoutMs != null) p["timeoutMs"] = timeoutMs;
        return (await RequestAsync(method, p, token).ConfigureAwait(false))!.GetValue<string>();
    }
    static JsonObject AgentOptions(int? rounds, int? calls, int? context, int? results, bool? compact, string? identity, bool persist = false)
    {
        var p = new JsonObject();
        if (rounds != null) p["maxToolRounds"] = rounds; if (calls != null) p["maxToolCalls"] = calls;
        if (context != null) p["maxContextBytes"] = context; if (results != null) p["maxToolResultBytes"] = results;
        if (compact != null) p["compact"] = compact; if (persist) p["persist"] = true; if (identity != null) p["toolIdentity"] = identity;
        return p;
    }
    public Task<JsonNode?> PauseAsync(string runId, CancellationToken cancellationToken = default) => RequestAsync("pauseRun", new() { ["runId"] = runId }, cancellationToken);
    public Task<JsonNode?> CancelAsync(string runId, CancellationToken cancellationToken = default) => RequestAsync("cancelRun", new() { ["runId"] = runId }, cancellationToken);
    public Task<JsonNode?> GetRunAsync(string runId, CancellationToken cancellationToken = default) => RequestAsync("getRun", new() { ["runId"] = runId }, cancellationToken);
    public Task<JsonNode?> ListRunsAsync(CancellationToken cancellationToken = default) => RequestAsync("listRuns", cancellationToken: cancellationToken);
    public Task<JsonNode?> DeleteRunAsync(string runId, CancellationToken cancellationToken = default) => RequestAsync("deleteRun", new() { ["runId"] = runId }, cancellationToken);
    public Task<JsonNode?> ResolveRunAsync(string runId, string callId, JsonNode? result, CancellationToken cancellationToken = default) => RequestAsync("resolveRun", new() { ["runId"] = runId, ["callId"] = callId, ["result"] = result?.DeepClone() }, cancellationToken);
    public Task<string> ResumeAsync(string runId, int? maxToolRounds, int? maxToolCalls, int? maxContextBytes, int? maxToolResultBytes, int? timeoutMs, bool? compact, string? toolIdentity, CancellationToken cancellationToken)
        => ResumeAsync(runId, maxToolRounds, maxToolCalls, maxContextBytes, maxToolResultBytes, timeoutMs, compact, toolIdentity, cancellationToken, null, null);
    public Task<string> ResumeAsync(string runId, int? maxToolRounds, int? maxToolCalls, int? maxContextBytes, int? maxToolResultBytes, int? timeoutMs, bool? compact, string? toolIdentity, CancellationToken cancellationToken, int? modelTimeoutMs, int? maxStagnantRounds)
        => ResumeAsync(runId, maxToolRounds, maxToolCalls, maxContextBytes, maxToolResultBytes, timeoutMs, compact, toolIdentity, cancellationToken, modelTimeoutMs, maxStagnantRounds, null, null, null);
    public async Task<string> ResumeAsync(string runId, int? maxToolRounds = null, int? maxToolCalls = null, int? maxContextBytes = null, int? maxToolResultBytes = null, int? timeoutMs = null, bool? compact = null, string? toolIdentity = null, CancellationToken cancellationToken = default, int? modelTimeoutMs = null, int? maxStagnantRounds = null, int? maxTokens = null, int? contextWindowTokens = null, bool? autoCompact = null)
    {
        var p = AgentOptions(maxToolRounds, maxToolCalls, maxContextBytes, maxToolResultBytes, compact, toolIdentity);
        TokenOptions(BudgetOptions(p, modelTimeoutMs, maxStagnantRounds), maxTokens, contextWindowTokens, autoCompact);
        p["runId"] = runId; if (timeoutMs != null) p["timeoutMs"] = timeoutMs;
        return (await RequestAsync("resumeRun", p, cancellationToken).ConfigureAwait(false))!.GetValue<string>();
    }
    static JsonObject TokenOptions(JsonObject p, int? maxTokens, int? contextWindowTokens, bool? autoCompact)
    {
        if (maxTokens != null) p["maxTokens"] = maxTokens;
        if (contextWindowTokens != null) p["contextWindowTokens"] = contextWindowTokens;
        if (autoCompact != null) p["autoCompact"] = autoCompact;
        return p;
    }
    static JsonObject NewOptions(JsonObject? options, params string[] allowed)
    {
        if (options != null && options.Any(pair => !allowed.Contains(pair.Key))) throw new AgentPortException("invalid_params");
        return options == null ? new() : (JsonObject)options.DeepClone();
    }
    public Task<JsonNode?> InspectImageAsync(byte[] image, string text, string? detail = null, string? model = null, int? timeoutMs = null, int? maxTokens = null, int? contextWindowTokens = null, CancellationToken cancellationToken = default)
    {
        if (image == null || image.Length == 0 || image.Length > 2 * 1024 * 1024) throw new AgentPortException("invalid_params");
        var mime = image.AsSpan().StartsWith(new byte[] {137,80,78,71,13,10,26,10}) ? "image/png" : image.AsSpan().StartsWith(new byte[] {255,216,255}) ? "image/jpeg" : null;
        if (mime == null || detail is not (null or "auto" or "low" or "high")) throw new AgentPortException("invalid_params");
        var p = TokenOptions(new() { ["text"] = text, ["image"] = Convert.ToBase64String(image), ["mimeType"] = mime }, maxTokens, contextWindowTokens, null);
        if (detail != null) p["detail"] = detail; if (model != null) p["model"] = model; if (timeoutMs != null) p["timeoutMs"] = timeoutMs;
        return RequestAsync("inspectImage", p, cancellationToken);
    }
    public Task<JsonNode?> SearchWebAsync(string text, string webSearch = "required", string? model = null, int? timeoutMs = null, int? maxTokens = null, int? contextWindowTokens = null, CancellationToken cancellationToken = default)
    {
        if (webSearch is not ("off" or "auto" or "required")) throw new AgentPortException("invalid_params");
        var p = TokenOptions(new() { ["text"] = text, ["webSearch"] = webSearch }, maxTokens, contextWindowTokens, null);
        if (model != null) p["model"] = model; if (timeoutMs != null) p["timeoutMs"] = timeoutMs;
        return RequestAsync("searchWeb", p, cancellationToken);
    }
    public Task<JsonNode?> CreateAgentSessionAsync(string name, string? model = null, string? instructions = null, string? reasoningEffort = null, bool persist = false, IReadOnlyList<string>? allowedTools = null, string? summary = null, CancellationToken cancellationToken = default)
    {
        var p = new JsonObject { ["name"] = name, ["persist"] = persist, ["allowedTools"] = new JsonArray((allowedTools ?? Array.Empty<string>()).Select(x => (JsonNode?)JsonValue.Create(x)).ToArray()) };
        if (model != null) p["model"] = model; if (instructions != null) p["instructions"] = instructions; if (reasoningEffort != null) p["reasoningEffort"] = reasoningEffort; if (summary != null) p["summary"] = summary;
        return RequestAsync("createAgentSession", p, cancellationToken);
    }
    public Task<JsonNode?> ListAgentSessionsAsync(CancellationToken cancellationToken = default) => RequestAsync("listAgentSessions", cancellationToken: cancellationToken);
    public Task<JsonNode?> GetAgentSessionAsync(string sessionId, CancellationToken cancellationToken = default) => RequestAsync("getAgentSession", new() { ["sessionId"] = sessionId }, cancellationToken);
    public Task<JsonNode?> OpenAgentSessionAsync(string sessionId, CancellationToken cancellationToken = default) => RequestAsync("openAgentSession", new() { ["sessionId"] = sessionId }, cancellationToken);
    public Task<JsonNode?> CloseAgentSessionAsync(string sessionId, CancellationToken cancellationToken = default) => RequestAsync("closeAgentSession", new() { ["sessionId"] = sessionId }, cancellationToken);
    public Task<JsonNode?> DeleteAgentSessionAsync(string sessionId, CancellationToken cancellationToken = default) => RequestAsync("deleteAgentSession", new() { ["sessionId"] = sessionId }, cancellationToken);
    public Task<JsonNode?> UpdateAgentSessionAsync(string sessionId, int expectedRevision, JsonObject changes, CancellationToken cancellationToken = default)
    {
        var p = NewOptions(changes, "instructions", "summary", "allowedTools", "name"); p["sessionId"] = sessionId; p["expectedRevision"] = expectedRevision;
        return RequestAsync("updateAgentSession", p, cancellationToken);
    }
    static JsonObject TurnOptions(JsonObject? options, bool send)
    {
        var allowed = new[] {"timeoutMs", "modelTimeoutMs", "maxTokens", "contextWindowTokens", "autoCompact", "maxToolRounds", "maxToolCalls", "maxContextBytes", "maxToolResultBytes", "maxStagnantRounds", "compact", "toolIdentity"};
        var p = NewOptions(options, send ? allowed.Concat(new[] {"observations", "webSearch"}).ToArray() : allowed);
        if (p["webSearch"] is JsonNode search && search.GetValue<string>() is not ("off" or "auto" or "required")) throw new AgentPortException("invalid_params");
        return p;
    }
    public Task<JsonNode?> SendAgentTurnAsync(string sessionId, string turnId, int expectedRevision, string text, JsonObject? options = null, CancellationToken cancellationToken = default)
    {
        var p = TurnOptions(options, true); p["sessionId"] = sessionId; p["turnId"] = turnId; p["expectedRevision"] = expectedRevision; p["text"] = text;
        if (!p.ContainsKey("webSearch")) p["webSearch"] = "off";
        return RequestAsync("sendAgentTurn", p, cancellationToken);
    }
    public Task<JsonNode?> ResumeAgentTurnAsync(string sessionId, string turnId, JsonObject? options = null, CancellationToken cancellationToken = default)
    {
        var p = TurnOptions(options, false); p["sessionId"] = sessionId; p["turnId"] = turnId;
        return RequestAsync("resumeAgentTurn", p, cancellationToken);
    }
    public Task<JsonNode?> CancelAgentTurnAsync(string sessionId, string turnId, CancellationToken cancellationToken = default) => RequestAsync("cancelAgentTurn", new() { ["sessionId"] = sessionId, ["turnId"] = turnId }, cancellationToken);
    public Task<JsonNode?> PauseAgentTurnAsync(string sessionId, string turnId, CancellationToken cancellationToken = default) => RequestAsync("pauseAgentTurn", new() { ["sessionId"] = sessionId, ["turnId"] = turnId }, cancellationToken);
    public Task<JsonNode?> GetAgentTurnAsync(string sessionId, string turnId, CancellationToken cancellationToken = default) => RequestAsync("getAgentTurn", new() { ["sessionId"] = sessionId, ["turnId"] = turnId }, cancellationToken);
    public Task<JsonNode?> ResolveAgentTurnAsync(string sessionId, string turnId, string callId, JsonNode? result, CancellationToken cancellationToken = default) => RequestAsync("resolveAgentTurn", new() { ["sessionId"] = sessionId, ["turnId"] = turnId, ["callId"] = callId, ["result"] = result?.DeepClone() }, cancellationToken);
    public Task<JsonNode?> GetUsageAsync(CancellationToken cancellationToken = default) => RequestAsync("getUsage", cancellationToken: cancellationToken);
    public Task<JsonNode?> SaveChatAsync(string chatId, CancellationToken cancellationToken = default) => RequestAsync("saveChat", new() { ["chatId"] = chatId }, cancellationToken);
    public Task<JsonNode?> RestoreChatAsync(string chatId, CancellationToken cancellationToken = default) => RequestAsync("restoreChat", new() { ["chatId"] = chatId }, cancellationToken);
    public Task<JsonNode?> DeleteChatAsync(string chatId, CancellationToken cancellationToken = default) => RequestAsync("deleteChat", new() { ["chatId"] = chatId }, cancellationToken);
    public Task<JsonNode?> ListChatsAsync(CancellationToken cancellationToken = default) => RequestAsync("listChats", cancellationToken: cancellationToken);
    static JsonObject BudgetOptions(JsonObject p, int? modelTimeoutMs, int? maxStagnantRounds)
    {
        if (modelTimeoutMs != null) p["modelTimeoutMs"] = modelTimeoutMs;
        if (maxStagnantRounds != null) p["maxStagnantRounds"] = maxStagnantRounds;
        return p;
    }
    public ValueTask DisposeAsync()
    {
        lock (disposalLock) return new ValueTask(disposalTask ??= DisposeCoreAsync());
    }
    async Task DisposeCoreAsync()
    {
        closed = true;
        foreach (var source in pending.Values) { source.Finish(discardQueued: true); }
        if (process != null) {
            try { process.StandardInput.Close(); } catch { }
            try { await process.WaitForExitAsync().WaitAsync(TimeSpan.FromSeconds(2)).ConfigureAwait(false); }
            catch (TimeoutException) { try { process.Kill(true); } catch { } await process.WaitForExitAsync().ConfigureAwait(false); }
        }
        if (reader != null) await reader.ConfigureAwait(false);
        await startLock.WaitAsync().ConfigureAwait(false);
        try { try { process?.Kill(true); } catch { } process?.Dispose(); process = null; }
        finally { startLock.Release(); }
    }
    public ValueTask CloseAsync() => DisposeAsync();
}
