"""Run with an installed AgentPort wheel and a trusted inventory configuration."""
import asyncio
import sys
import uuid
from agentport import AgentPort, AgentPortError

async def main():
    async with AgentPort("Offline inventory", profile="inventory-" + uuid.uuid4().hex) as client:
        await client.configure_file(sys.argv[1])
        tools = await client.list_tools()
        assert any(t["name"] == "inventory.stock" and t["permission"] == "ask" for t in tools)
        try:
            await client.call_tool("inventory.stock", {"item": "pencil"})
        except AgentPortError as error:
            assert error.code == "permission_denied"
            print("Refused without host approval")
        else:
            raise AssertionError("Expected refusal")
        client.on_approval(lambda p: p["server"] == "inventory" and p["name"] == "inventory.stock" and p["arguments"] == {"item": "pencil"})
        result = await client.call_tool("inventory.stock", {"item": "pencil"})
        assert result == {"content": [{"type": "text", "text": "12"}]}
        print("Approved: pencil stock = 12")

asyncio.run(main())
