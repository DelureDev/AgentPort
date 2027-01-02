# Use MCP tools and saved notes

[Install a platform SDK](GUIDE.md) · [Security](../SECURITY.md) · [Protocol](PROTOCOL.md) · [Transport details](MCP-TRANSPORT.md)

AgentPort is an MCP **client**. It connects your local app to servers you choose. It does not expose your ChatGPT session as an MCP server. ChatGPT is the only supported model provider. A host can use tools without any model.

| Action | Who receives what |
| --- | --- |
| Configure | The core starts each local executable or contacts the specified HTTP endpoint for initialization and discovery. |
| List tools | The host receives the current MCP catalog, including denied entries and their policies. This does not run a tool. |
| Direct call | The selected server receives the tool name and validated arguments if approved. The result goes back to the app. No inference request is made. |
| Model-assisted run | OpenAI receives the task and available function descriptions and schemas. The core validates model requests and applies permissions locally. Results of successful calls go back to OpenAI for the answer. |
| Chat | The normal conversation uses no tools. Only notes selected by the host for that request are attached. |

## Run the sample

Install the [Python wheel](GUIDE.md#python) and run this from the checkout root. The [example server](../examples/mcp_inventory.py) returns fixed stock counts. It requires only Python. Inspect the script before starting it.

```python
import asyncio
from pathlib import Path
import sys
from agentport import AgentPort

async def main():
    config = {
        "mcpServers": {"inventory": {
            "command": str(Path(sys.executable).resolve()),
            "args": ["-I", str(Path("examples/mcp_inventory.py").resolve(strict=True))]
        }},
        "permissions": {"inventory.stock": "ask"}
    }
    async with AgentPort("Inventory demo") as client:
        await client.configure(config)
        print([tool["name"] for tool in await client.list_tools()])

        def approve(request):
            if (request["server"] != "inventory"
                    or request["name"] != "inventory.stock"
                    or request["arguments"] != {"item": "pencil"}):
                return False
            return input("Read the sample pencil count? [y/N] ").strip().lower() == "y"

        client.on_approval(approve)
        result = await client.call_tool("inventory.stock", {"item": "pencil"})
        print(result["content"][0]["text"])  # 12 after approval

asyncio.run(main())
```

Declining the call raises `permission_denied`. For both outcomes use the [offline examples in four languages](../examples/README.md) or run `python scripts/check_live.py --offline` with the verified release files. Add `--packages out/local` after a [local build](LOCAL-BUILD.md). For a model-assisted task, first show the [usage disclosure](INTEGRATION.md), obtain a connected session and ask the user before calling `await client.run("Check how many pencils are in stock.")`. Model selection and tool use can vary.

## Configure a server

The SDK accepts a configuration object or an explicit local JSON file. It never searches your computer for configurations. **Only load files the host and user trust.** Never load configuration from a model response, an unreviewed download or a newly opened repository. A configuration can execute a program or connect to a network service immediately, before any approval prompt.

```json
{
  "provider": "chatgpt",
  "memory": false,
  "mcpServers": {
    "catalog": {
      "url": "https://example.invalid/mcp",
      "tokenEnv": "AGENTPORT_MCP_CATALOG"
    }
  },
  "permissions": {
    "catalog.search": "ask",
    "catalog.update": "deny",
    "local.export": "ask"
  }
}
```

Replace the placeholder with your own trusted endpoint and actual tool names. For an unauthenticated server omit `tokenEnv`. For HTTPS bearer authentication, set a dedicated service credential in the core's launch environment before starting the SDK. Never use a ChatGPT credential here. The service receives its own bearer during discovery as well as calls. Keep secrets out of URLs, arguments, JSON, prompts, notes and logs. Redirects and HTTP proxies are disabled for the MCP client. Plain HTTP is limited to literal loopback addresses without bearer authentication.

Local commands must specify the absolute executable path (an `.exe` on Windows) and an optional array of literal arguments. Use absolute paths to scripts and data. There is no shell expansion, inherited PATH or home directory. The working directory is temporary. A local process still has your OS privileges. AgentPort cannot contain a malicious program. Use a separate account or a sandbox when appropriate.

A successful `configure` replaces the full configuration and clears the conversation. Include **all** desired policies each time. A failed discovery keeps the previous configuration active. Stop using tools if your intended policy failed to load. Reconfigure to refresh discovery, reconnect or switch endpoints. `configure({})` disconnects servers and resets all settings, including local policy. Closing the client discards configuration. Sign-out disconnects servers and turns off notes while retaining policies on registered host handlers until reconfiguration or close.

## Decide which actions can run

| Policy | Effect |
| --- | --- |
| `ask` | Default for every MCP tool. Each call needs an explicit boolean `true` from the approval handler. No handler, rejection or an exception denies the call. |
| `deny` | The model does not see the tool. A direct call cannot execute it. |
| `allow` | Skip the prompt unless the run has member tool grants. Use only for reviewed, low-risk actions. Explicitly registered local handlers default to this policy for protocol 1 compatibility. |

Use the full name `server.tool` for MCP and `local.handler` for host handlers. An approval includes the server ID, full name, arguments, request ID and provider. Map the server ID to the verified endpoint in your own configuration. Display the exact target and arguments safely. Prompt separately for each consequential action. A model or tool claiming that the user consented carries no authority. The model can see eligible definitions before any call approval. Do not put sensitive data in descriptions or schemas.

The current client supports the [MCP tools subset](MCP-TRANSPORT.md). Limits include 16 servers, 64 tools, 256 policy entries, 30 seconds for discovery and 120 seconds for direct calls. Allow up to 500 ms more for [HTTP session cleanup](MCP-TRANSPORT.md) on replacement, sign-out or close. There is no automatic call retry. A timeout or disconnect can leave the outcome unknown. Check the target service before retrying. Reconfigure first after an interrupted exchange.

For [teams with grants](TEAMS.md#grant-tools-to-a-member), the host must authorize the exact `server.tool` for each member. Global `deny` still blocks access. Both coordinator and member calls require explicit approval, even with `allow`. Display the optional `agent` and `callId` with the destination and arguments. A server name in model text has no authority.

## Agent call policies

Since 0.4.0, AgentPort exposes available boolean `annotations` on catalog entries. `readOnlyHint`, `destructiveHint` and `idempotentHint` describe the server's claims. They cannot grant permission or prove that retry is safe. Configure `operationKeys` to map a qualified tool name to its existing top-level string key argument. Use [external receipt verification](AGENT-RUNS.md#reconcile-a-missing-result) on ambiguous outcomes. Direct `callTool` remains outside the agent journal.

By default, the core dispatches one call at a time. `parallelTools` is a list of qualified tools the host has verified are independent reads. The core can pair adjacent eligible calls in the same round, after both pass authorization. Local callbacks must be concurrency-safe. Remote calls require separate server connections, `readOnlyHint: true` and no positive destructive hint. Key-bound actions never qualify. Review independence even across two aliases that might point at the same underlying resource. Clients must associate replies by call ID.

## Save a note and choose when to use it

Notes are off by default. Enable them in the complete configuration. They are scoped to one app and profile and share the encrypted local record and OS-protected key used for sessions. A note write fails if protected storage is unavailable. Neither the model nor an MCP server has a built-in method to browse, save or delete notes.

```python
# Use an existing client. Include mcpServers and permissions here if needed.
await client.configure({"memory": True})
await client.remember("units", "Use metric units.")
print(await client.recall("units"))
# Only after consent and a connected session. This sends the selected note to OpenAI.
answer = await client.chat("Suggest a walking route length.", memory_keys=["units"])
await client.forget("units")
```

Keys use 1–64 ASCII letters, digits, periods, underscores or hyphens. A value holds 1–8192 UTF-8 bytes. Each profile allows 128 entries and 128 KiB of serialized notes. Select at most 16 keys per request. A missing key returns null from `recall` and fails a selection with `memory_missing`.

Closing preserves saved notes. Disabling memory hides them. `clear` clears chat history. `forget` deletes one note and sign-out clears all notes for the profile. Model answers and tool calls can repeat selected data. Deletion does not retract prior transmissions or erase copies in earlier answers, host logs or external services.

See the SDK examples for [JavaScript and TypeScript](../sdks/typescript/README.md), [Python](../sdks/python/README.md) and [C#](../sdks/dotnet/README.md).
