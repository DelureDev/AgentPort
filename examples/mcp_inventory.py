"""Read-only stdio MCP example. All inventory is synthetic. No network or file access."""
import json
import sys


def respond(request):
    method = request.get("method")
    if method == "initialize":
        return {"protocolVersion": "2025-11-25", "capabilities": {"tools": {}},
                "serverInfo": {"name": "sample-inventory", "version": "1.0.0"}}
    if method == "tools/list":
        return {"tools": [{
            "name": "stock", "description": "Check the sample stock for a pencil or pen.",
            "inputSchema": {"type": "object", "properties": {
                "item": {"type": "string", "enum": ["pencil", "pen"]}},
                "required": ["item"], "additionalProperties": False}}]}
    if method == "tools/call" and request["params"]["name"] == "stock":
        item = request["params"]["arguments"]["item"]
        quantity = {"pencil": 12, "pen": 4}[item]
        return {"content": [{"type": "text", "text": str(quantity)}]}
    if method == "ping":
        return {}
    raise ValueError()


if __name__ == "__main__":
    for line in sys.stdin:
        frame = json.loads(line)
        if "id" not in frame:
            continue
        reply = {"jsonrpc": "2.0", "id": frame["id"]}
        try:
            reply["result"] = respond(frame)
        except (KeyError, ValueError, TypeError):
            reply["error"] = {"code": -32602, "message": "Unsupported sample request"}
        print(json.dumps(reply), flush=True)
