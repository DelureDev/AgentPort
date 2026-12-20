"""Try one local MCP tool with the installed Python SDK. No ChatGPT account needed."""
import asyncio
from pathlib import Path
import sys
import uuid

from agentport import AgentPort, AgentPortError


def read_choice(question):
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        return ""
    try:
        return input(question).strip().lower()
    except EOFError:
        return ""


def approve(request, item):
    if (request.get("server") != "inventory"
            or request.get("name") != "inventory.stock"
            or request.get("arguments") != {"item": item}
            or item not in ("pencil", "pen")):
        return False
    return read_choice(f"Allow inventory.stock to check {item} once? [y/N] ") == "y"


async def lookup(client, item):
    client.on_approval(lambda request: approve(request, item))
    try:
        result = await client.call_tool("inventory.stock", {"item": item})
    except AgentPortError as error:
        if error.code != "permission_denied":
            raise
        print("Declined. The tool did not run.")
        return
    # This particular server only returns a single numeric text result.
    count = result["content"][0]["text"]
    if not isinstance(count, str) or not count.isascii() or not count.isdigit():
        raise ValueError("Unexpected stock count")
    print(f"In stock: {int(count)} {item}s.")


async def main():
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        print("Open an interactive terminal. No tools started.")
        return
    print("Sample inventory  /  Local data only")
    server = Path(__file__).with_name("mcp_inventory.py").resolve(strict=True)
    async with AgentPort("Inventory demo", profile="demo-" + uuid.uuid4().hex) as client:
        if (await client.get_session())["state"] != "signed-out":
            raise RuntimeError("Unexpected session")
        print("Signed out. No ChatGPT requests.")
        # Discovery starts only the included, read-only sample server.
        await client.configure({
            "mcpServers": {"inventory": {
                "command": str(Path(sys.executable).resolve()), "args": ["-I", str(server)]
            }},
            "permissions": {"inventory.stock": "ask"},
        })
        tools = await client.list_tools()
        if len(tools) != 1 or tools[0]["name"] != "inventory.stock" or tools[0]["permission"] != "ask":
            raise RuntimeError("Unexpected inventory tool")
        while True:
            item = read_choice("\nItem (pencil or pen, Enter to quit) > ")
            if not item:
                break
            if item not in ("pencil", "pen"):
                print("Type pencil or pen.")
                continue
            await lookup(client, item)
        # Clear this demo's connections only. No account was connected.
        session = await client.sign_out()
        if session["state"] != "signed-out" or await client.list_tools():
            raise RuntimeError("Unexpected state after disconnect")
    print("Inventory disconnected. Still signed out.")


if __name__ == "__main__":
    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        print("\nCancelled.")
    except AgentPortError as error:
        sys.exit(f"AgentPort error {error.code}. See docs/FAQ.md.")
    except Exception:
        sys.exit("Demo stopped. Check the installed SDK and sample files.")
