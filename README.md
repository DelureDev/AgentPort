![AgentPort — ChatGPT for local apps](docs/assets/banner.svg)

[![0.3.1 private preview · MIT · Windows, macOS and Linux](docs/assets/badges.svg)](docs/VERIFICATION.md)

**Let people use their own ChatGPT plan in your local app.** AgentPort handles browser sign-in, session refresh, streaming and tool calls. Each SDK starts a bundled Rust process on the user's computer. You don't need to distribute an API key or operate a relay server.

[Try it without signing in](#try-it-without-signing-in) · [Install an SDK](docs/GUIDE.md#install-the-sdk) · [Account and data safety](#account-and-data-safety)

## Why AgentPort?

Suppose you're building a desktop file organizer. Show people which filenames will leave their computer, ask ChatGPT for a sorting plan and preview the proposed moves. Your app decides what to send and waits for confirmation before moving anything.

| What your app needs | How to do it |
| --- | --- |
| Stream an answer and ask follow-up questions | `chat` keeps the conversation in memory. |
| Let ChatGPT use specific functions or MCP tools for one task | `run` starts a separate task with the tools you expose. |
| Look up stock without a model request | Call a configured MCP tool [directly](examples/README.md). |

Each user needs their own eligible plan for model requests. Workspace and regional restrictions apply. Sharing one subscription through a backend, reselling access or putting plan usage behind a paywall falls outside this integration. Review [host responsibilities](docs/INTEGRATION.md) and [OpenAI's terms](https://openai.com/policies/sign-in-with-chatgpt-terms/).

## Try it without signing in

From a clean checkout with Python 3.11+ and the [Rust build prerequisites](docs/LOCAL-BUILD.md), run these commands. On Windows you can replace `python` with `py -3.13`.

```sh
python scripts/build_local.py --sdk python
python scripts/check_live.py --offline --packages out/local
```

The first build may download dependencies. The check installs the wheel in a temporary environment and starts a [sample inventory server](examples/mcp_inventory.py). It first refuses an unapproved lookup, then allows one request for **12 pencils**. No model request or account is involved.

Already have the private draft? [Verify the downloads](docs/SIGNING.md) and run `python scripts/check_live.py --offline` with the wheel and `SHA256SUMS` in `out/packages/`. To run every language example, follow the [offline walkthrough](examples/README.md).

## First conversation

[Python 3.10+](sdks/python/README.md) · [Node.js 22+ for JavaScript and TypeScript](sdks/typescript/README.md) · [.NET 8+ for C#](sdks/dotnet/README.md)

[Install one package for your platform](docs/GUIDE.md#install-the-sdk). Windows x64, Apple Silicon macOS and glibc Linux x64/ARM64 are supported. Packages are available from local builds or the private draft. Nothing has been published to a registry.

Run this example only after consent. It sends three invented filenames to OpenAI. Usage counts against the connected plan and may spend extra credits if enabled. No files are read or moved.

```python
import asyncio
from agentport import AgentPort

async def main():
    async with AgentPort("Folder preview") as client:
        session = await client.get_session()
        if session["state"] != "connected":
            session = await client.sign_in()
        if session.get("warning"):
            print(session["warning"])
        if session["state"] != "connected":
            print(session["state"])
            return
        client.on_text(lambda text: print(text, end="", flush=True))
        await client.chat(
            "Suggest folders for invoice-24.pdf, invoice-25.pdf and beach.jpg. "
            "Return one proposed move per line."
        )

asyncio.run(main())
```

## Account and data safety

![The host chooses data and approvals. The local Rust core connects to OpenAI, optional MCP servers and protected local storage.](docs/assets/architecture.svg)

- **Sign in only in your browser.** Check `auth.openai.com`. Never paste passwords, codes or callback URLs into an app. The SDK exposes session status, optional email and warnings. It has no token export method.
- **Model requests go directly to OpenAI.** AgentPort runs no backend or telemetry service. Your app chooses prompts, tool data and saved notes. Connecting your plan does not import [your ChatGPT conversations](https://developers.openai.com/siwc/token-sharing-open-source).
- **AgentPort is an MCP client.** Review servers before connecting. Discovery can start a local process with your OS privileges. MCP calls ask for approval by default. Local handlers registered by the host default to allow.
- **Trust the installed app and its distributor.** A malicious host can misuse its access. [Check the signed manifest](docs/SIGNING.md), review [what leaves your machine](docs/FAQ.md#what-leaves-my-computer) and know [how to disconnect](SECURITY.md#disconnect-and-recover).

[FAQ](docs/FAQ.md) · [Documentation](docs/README.md) · [Security](SECURITY.md) · [Test results](docs/VERIFICATION.md) · [MIT license](LICENSE)

AgentPort is independent of OpenAI.
