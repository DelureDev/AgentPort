using AgentPort;
var reader=new TeamAgent("reader","Read synthetic text", "offline-child","high");
var (name,instructions,model,effort)=reader;
var team=new AgentTeam(new TeamAgent[][] {new[]{reader}});
team.Deconstruct(out var stages);
if(name!="reader" || instructions!=reader.Instructions || model!="offline-child" || effort!="high" || stages[0][0]!=reader)throw new Exception("old API");
await using var client=new AgentPortClient("Temporary compatibility probe", "compat-"+Guid.NewGuid().ToString("N"));
if((await client.GetSessionAsync())?["state"]?.GetValue<string>()!="signed-out")throw new Exception("session");
try { await client.ListModelsAsync(); throw new Exception("auth barrier missing"); }
catch (AgentPortException e) when (e.Code == "reauth_required") {}
try{await client.RunAsync("test",model:"offline",maxContextBytes:1,team:team);throw new Exception("budget missing");}
catch(AgentPortException e) when (e.Code=="budget" && e.ErrorData?["reason"]?.GetValue<string>()=="context_limit"){
  var id=e.ErrorData!["runId"]!.GetValue<string>();
  if((await client.GetRunAsync(id))?["team"]?["stages"]?[0]?[0]?["name"]?.GetValue<string>()!="reader")throw new Exception("team");
  await client.DeleteRunAsync(id);
}
Console.WriteLine("PASS prior .NET consumer with AgentPort assembly "+typeof(TeamAgent).Assembly.GetName().Version);

async Task Require(Task operation, string code){
    try { await operation; throw new Exception("accepted unsupported feature"); }
    catch (AgentPortException e) when (e.Code == code) { Console.WriteLine("PASS "+code); }
}
await Require(client.InspectImageAsync(new byte[]{255,216,255},"test"),"unsupported_vision");
await Require(client.SearchWebAsync("test"),"unsupported_web_search");
await Require(client.GetActivityAsync(),"unsupported_activity");
await Require(client.CreateAgentSessionAsync("test"),"unsupported_agent_sessions");
if((await client.GetSessionAsync())?["state"]?.GetValue<string>()!="signed-out")throw new Exception("session");
