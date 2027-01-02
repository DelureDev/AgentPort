using System.Net;
using System.Text.Json.Nodes;
using AgentPort;

const string App = "AgentPortSessionsExample", Identity = "synthetic-catalog-v1";
JsonObject ReadCatalog(JsonObject _) => new() {["item"]="synthetic-pencil",["stock"]=17};
string TerminalText(string text) => new string(text.Select(c => char.IsControl(c) ? '�' : c).ToArray());
string InlineCitations(JsonNode result) {
    var text=result["text"]!.GetValue<string>(); var cursor=0; var output="";
    foreach(var c in (result["citations"]?.AsArray() ?? new JsonArray()).OrderBy(c=>c!["startIndex"]!.GetValue<int>())) {
        var start=c!["startIndex"]!.GetValue<int>(); var end=c["endIndex"]!.GetValue<int>(); var url=c["url"]!.GetValue<string>();
        if(start<cursor||end<=start||end>text.Length||url.Any(char.IsControl)||!Uri.TryCreate(url,UriKind.Absolute,out var uri)||uri.Scheme is not ("http" or "https")) continue;
        output+=WebUtility.HtmlEncode(text[cursor..start])+"<a href=\""+WebUtility.HtmlEncode(url)+"\" rel=\"noreferrer\">"+WebUtility.HtmlEncode(text[start..end])+"</a>";
        cursor=end;
    }
    return output+WebUtility.HtmlEncode(text[cursor..]);
}
JsonObject ResearchFixture() => new() {["text"]="Python <docs>",["citations"]=new JsonArray(new JsonObject {["url"]="https://docs.python.org/3/library/stdtypes.html",["startIndex"]=7,["endIndex"]=13})};
void Check(bool ok){if(!ok)throw new Exception("Offline fixture assertion failed");}
async Task Run(AgentPortClient? client, byte[] image, string model, JsonObject state, string? file=null) {
    if(client!=null) {
        client.RegisterTool("read_catalog","Read fixed synthetic catalog stock",new() {["type"]="object",["properties"]=new JsonObject(),["additionalProperties"]=false},p=>Task.FromResult<JsonNode?>(ReadCatalog(p)));
        client.OnApproval(p=>p["name"]?.GetValue<string>()=="local.read_catalog"&&p["arguments"] is JsonObject a&&a.Count==0);
        await client.ConfigureAsync(new JsonObject { ["permissions"] = new JsonObject { ["local.read_catalog"] = "ask" } });
    }
    var visual=client==null ? new JsonObject {["text"]="Synthetic screenshot observation: pencil selected."} : await client.InspectImageAsync(image,"Describe this explicitly selected image.",model:model);
    var research=client==null ? ResearchFixture() : await client.SearchWebAsync("Find the public Python documentation for dictionaries.",model:model,webSearch:"required");
    Console.WriteLine(TerminalText(InlineCitations(research!)));
    var session=client==null ? new JsonObject {["sessionId"]="fixture-session",["revision"]=0} : await client.CreateAgentSessionAsync("Synthetic catalog",model:model,persist:true,allowedTools:new[]{"local.read_catalog"});
    var sid=session!["sessionId"]!.GetValue<string>(); var tid=Guid.NewGuid().ToString("N");state["sessionId"]=sid;state["turnId"]=tid;
    // Record IDs before submission; never blindly repeat a possibly completed turn.
    if(file!=null){await using var stream=new FileStream(file,FileMode.CreateNew);await using var writer=new StreamWriter(stream);await writer.WriteAsync(state.ToJsonString());}
    var options=new JsonObject {["observations"]=new JsonArray(visual!["text"]!.GetValue<string>(),research!["text"]!.GetValue<string>()),["webSearch"]="required",["toolIdentity"]=Identity,["maxToolCalls"]=8,["maxToolRounds"]=4,["maxTokens"]=12000};
    if(client==null)Check(options["observations"]!.AsArray().Count==2&&ReadCatalog(new())["stock"]!.GetValue<int>()==17);
    var turn=client==null ? new JsonObject {["text"]="Synthetic catalog: 17 pencils.",["citations"]=new JsonArray()} : await client.SendAgentTurnAsync(sid,tid,session["revision"]!.GetValue<int>(),"Read catalog stock and explain it alongside the observations.",options);
    Console.WriteLine(TerminalText(InlineCitations(turn!)));
    if(client!=null) await client.CloseAgentSessionAsync(sid);
}
try {
    var options=new Dictionary<string,string>();
    for(int i=0;i<args.Length;i++){
        var flag=args[i];if(flag is not ("--live" or "--reopen" or "--profile" or "--model" or "--image" or "--state"))throw new Exception("Unknown option");
        options[flag]=flag is "--live" or "--reopen" ? "true" : ++i<args.Length ? args[i] : throw new Exception("Missing value");
    }
    if(!options.ContainsKey("--live")) {
        Console.WriteLine("OFFLINE fixture: no login, Core process or inference.");
        await using(var sdk=new AgentPortClient(App)){
            try{await sdk.InspectImageAsync(new byte[]{71,73,70},"invalid fixture");throw new Exception("Expected format guard");}catch(AgentPortException e){Check(e.Code=="invalid_params");}
        }
        Check(TerminalText("\u001b]0;title\u0007\u009b")=="�]0;title��");
        await Run(null,Array.Empty<byte>(),"fixture",new());
        Check(InlineCitations(ResearchFixture()).Contains("&lt;docs&gt;</a>"));
        Check(InlineCitations(new JsonObject {["text"]="<unsafe>",["citations"]=new JsonArray(new JsonObject {["url"]="javascript:alert(1)",["startIndex"]=0,["endIndex"]=8})})=="&lt;unsafe&gt;");
        return;
    }
    var reopen=options.ContainsKey("--reopen");
    if(!options.TryGetValue("--profile",out var profile)||(!reopen&&(!options.ContainsKey("--model")||!options.ContainsKey("--image"))))throw new Exception("--live needs --profile and, for new work, --model and --image");
    Console.WriteLine($"LIVE: uses existing sign-in for app {App}. Sends selected image, prompts, observations and synthetic tool output. At least three model operations plus tool follow-ups; hosted search and extra credits may consume plan allowance. Reopen only inspects local state. No login or retries.");
    if(Console.IsInputRedirected){Console.WriteLine("Declined. No SDK requests made.");return;}
    Console.Write("Type LIVE to continue: ");if(Console.ReadLine()!="LIVE")return;
    await using var client=new AgentPortClient(App,profile);
    if((await client.GetSessionAsync())?["state"]?.GetValue<string>()!="connected")throw new Exception("Sign in separately with this exact app/profile first.");
    var file=options.GetValueOrDefault("--state","agentport-session-state.json");
    if(reopen){
        var state=JsonNode.Parse(await File.ReadAllTextAsync(file))!;
        if(state["app"]!.GetValue<string>()!=App||state["profile"]!.GetValue<string>()!=profile)throw new Exception("State/profile mismatch");
        var sid=state["sessionId"]!.GetValue<string>();var session=await client.OpenAgentSessionAsync(sid);var turn=await client.GetAgentTurnAsync(sid,state["turnId"]!.GetValue<string>());
        Console.WriteLine($"Reopened revision: {session?["revision"]}; turn status: {turn?["status"]}");Console.WriteLine("Inspect recovery instructions before explicit resume; no turn was resubmitted.");
    }else{
        if(File.Exists(file))throw new Exception("State exists; use --reopen or choose another state file.");
        await using var source=File.OpenRead(options["--image"]);var size=source.Length;if(size is <=0 or >2097152)throw new Exception("Invalid image size");var image=new byte[(int)size];await source.ReadExactlyAsync(image);
        await Run(client,image,options["--model"],new(){["app"]=App,["profile"]=profile},file);
    }
}catch(AgentPortException e){Console.Error.WriteLine(e.Code);Environment.ExitCode=1;}
catch{Console.Error.WriteLine("Example failed; check options and inspect local state before recovery.");Environment.ExitCode=1;}
