"""Run from the installed verifier's fresh temporary QA directory only."""
import asyncio
from pathlib import Path
import re
import sys
import uuid

from agentport import AgentPort, AgentPortError


async def exercise(label, spec, tool, args, expected):
    name = "fixture." + tool
    seen = []

    def approve(request):
        if (request["server"], request["name"], request["arguments"]) != ("fixture", name, args):
            return False
        seen.append(name)
        return len(seen) > 1

    async with AgentPort("MCP interoperability", profile="interop-" + uuid.uuid4().hex) as client:
        assert (await client.get_session())["state"] == "signed-out"
        client.on_approval(approve)
        config = {"mcpServers": {"fixture": spec}}
        catalog = (await client.configure(config))["tools"]
        assert catalog == await client.list_tools()
        assert name in {item["name"] for item in catalog}
        assert all(item["permission"] == "ask" for item in catalog)
        try:
            await client.call_tool(name, args)
        except AgentPortError as error:
            assert error.code == "permission_denied"
        else:
            raise AssertionError("MCP refusal was ignored")
        assert seen == [name]
        for n in (2, 3):
            assert (await client.call_tool(name, args))["structuredContent"] == expected
            assert len(seen) == n
            await client.configure({})
            assert await client.list_tools() == []
            if n == 2:
                assert (await client.configure(config))["tools"] == catalog
        assert (await client.get_session())["state"] == "signed-out"
    print(f"PASS {label}, {len(catalog)} tools, refusal and two approved reads with rediscovery")


async def main():
    if not sys.flags.isolated or not __debug__ or Path.cwd() != Path(__file__).resolve().parent:
        raise RuntimeError("Run via sdks/verify_install.py --mcp-interop")
    node = str(Path(sys.argv[1]).resolve(strict=True))
    servers = Path.cwd() / "node_modules/@modelcontextprotocol"
    catalog = Path.cwd() / "catalog"
    catalog.mkdir()
    item = catalog / "fixture.txt"
    item.write_text("synthetic: 17", encoding="utf-8")
    fs = servers / "server-filesystem/dist/index.js"
    memory = servers / "server-memory/dist/index.js"
    if list(memory.parent.glob("memory.*")) or Path("graph.jsonl").exists():
        raise RuntimeError("Expected disposable empty graph storage")
    await exercise("Filesystem stdio", {"command": node, "args": [str(fs), "--read-only", str(catalog)]},
                   "read_text_file", {"path": str(item)}, {"content": "synthetic: 17"})
    graph = {"entities": [], "relations": []}
    await exercise("Memory stdio", {"command": node, "args": [str(memory)]}, "read_graph", {}, graph)
    server = await asyncio.create_subprocess_exec(
        node, "http.mjs", stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.DEVNULL)
    try:
        url = (await asyncio.wait_for(server.stdout.readline(), 15)).decode("ascii").strip()
        if not re.fullmatch(r"http://127\.0\.0\.1:[1-9][0-9]{0,4}/mcp", url):
            raise RuntimeError("Memory did not bind an ephemeral loopback endpoint")
        await exercise("Memory Streamable HTTP", {"url": url}, "read_graph", {}, graph)
    finally:
        server.stdin.close()
        try:
            await asyncio.wait_for(server.wait(), 5)
        except TimeoutError:
            server.kill()
            await server.wait()
            raise
    assert server.returncode == 0


if __name__ == "__main__":
    asyncio.run(main())
