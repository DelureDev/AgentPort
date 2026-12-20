using AgentPort;
using System.Text.Json.Nodes;

await using var client = new AgentPortClient("Offline inventory", "inventory-" + Guid.NewGuid().ToString("N"));
await client.ConfigureFileAsync(args[0]);
var tools = (await client.ListToolsAsync())!.AsArray();
if (!tools.Any(t => t!["name"]!.GetValue<string>() == "inventory.stock" && t["permission"]!.GetValue<string>() == "ask"))
    throw new Exception("Inventory tool missing");
var denied = false;
try { await client.CallToolAsync("inventory.stock", new() { ["item"] = "pencil" }); }
catch (AgentPortException error) when (error.Code == "permission_denied") { denied = true; }
if (!denied) throw new Exception("Expected refusal");
Console.WriteLine("Refused without host approval");
client.OnApproval((JsonObject p) => p["server"]!.GetValue<string>() == "inventory" &&
    p["name"]!.GetValue<string>() == "inventory.stock" &&
    JsonNode.DeepEquals(p["arguments"], new JsonObject { ["item"] = "pencil" }));
var result = await client.CallToolAsync("inventory.stock", new() { ["item"] = "pencil" });
if (!JsonNode.DeepEquals(result, JsonNode.Parse("{\"content\":[{\"type\":\"text\",\"text\":\"12\"}]}")))
    throw new Exception("Unexpected inventory result");
Console.WriteLine("Approved: pencil stock = 12");
