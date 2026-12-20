# AgentPort

Connect a local **Python, TypeScript, JavaScript or C#** app to the user's ChatGPT plan through [Sign in with ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source). Each SDK launches a bundled Rust process on the user's computer. The core handles browser sign-in, credentials, streaming responses and validated tool calls. Apps can connect to **MCP tools** over stdio or Streamable HTTP and save user-selected notes in the encrypted local profile.

[Quick start](GUIDE.md) · [MCP and memory](docs/MCP.md) · [FAQ](FAQ.md) · [Security](SECURITY.md) · [Host checklist](INTEGRATION.md) · [Protocol](docs/PROTOCOL.md) · [Verification](VERIFICATION.md) · [MIT](LICENSE)

## Can AgentPort steal my ChatGPT account?

**Never enter your ChatGPT password or one-time code in the host app.** Check that sign-in starts at `https://auth.openai.com` in your browser. Review the app name, account, workspace and permissions. Never share a callback URL, token or screenshot of the login flow.

The standard SDK exposes session status, optional email and a warning. OAuth tokens stay inside the local core. Model requests go directly to OpenAI. Configured MCP servers receive their own tool traffic. AgentPort never forwards ChatGPT credentials to them. There is no AgentPort backend, shared developer key or usage telemetry.

**You still need to trust the app and its distributor.** With permission, the app can consume your plan and send data to OpenAI. A compromised build or software running with your OS permissions could misuse a session. The local process boundary reduces accidental exposure. It cannot protect against a malicious host. [How storage works and how to disconnect](SECURITY.md).

## Pick an SDK

| Application | Install from a verified release asset | First example |
| --- | --- | --- |
| Python 3.10+ | One platform wheel | [asyncio](sdks/python/README.md) |
| JavaScript or TypeScript on Node.js 22+ | `agentport-connector-0.3.0-<RID>.tgz` | [ES modules](sdks/typescript/README.md) |
| C# on .NET 8+ | `AgentPort.<RID>.0.3.0.nupkg` | [async and await](sdks/dotnet/README.md) |

All three ship the executable for the selected platform. Use Windows x64, macOS 11+ on Apple Silicon, or Linux x64 / ARM64 with glibc 2.35+. End users need only their app's runtime. Python and .NET do not require Node.js. See [installation and platform notes](GUIDE.md#install-the-sdk).

## First conversation

After the user has reviewed the [data and usage disclosure](INTEGRATION.md) and chosen to connect, a Python application can run the following.

```python
import asyncio
from agentport import AgentPort

async def main():
    async with AgentPort("My App") as client:
        session = await client.get_session()
        if session["state"] != "connected":
            session = await client.sign_in()
        if session.get("warning"):
            print(session["warning"])
        if session["state"] == "connected":
            client.on_text(lambda delta: print(delta, end="", flush=True))
            await client.chat("Explain a solar eclipse in one sentence.")

asyncio.run(main())
```

`chat` keeps completed turns in memory. `run` starts a separate task with registered handlers and permitted MCP tools. A host can also call a configured MCP tool directly without signing in or sending a model request. There is no built-in access to your documents, shell or clipboard.

## Try MCP without an account

With the matching wheel and `SHA256SUMS` in `out/packages`, run this from a trusted checkout.

```sh
python scripts/check_live.py --offline
```

The check starts a [sample inventory server](examples/mcp_inventory.py), discovers its stock lookup, rejects an unapproved call and approves exactly one lookup for pencils. The answer is 12. It uses no ChatGPT credentials or model credits.

MCP is opt-in. **Review the server before configuring it.** A local server runs with your OS permissions as soon as discovery begins. Tool approval happens later. [Configure a server, set permissions and select saved notes](docs/MCP.md).

## Limits and release status

Access depends on the selected account, plan, workspace policy, location and model availability. Calls can consume plan allowance and additional credits if enabled. [Review usage settings](https://chatgpt.com/settings/usage). The SDK stops generation after a limit response until the host explicitly resumes it.

Version 0.3.0 is a **private release candidate**. Install reviewed local archives. There is no registry release or automatic binary download. [Verification results](VERIFICATION.md) distinguish offline and OS-backed checks from owner-operated live sign-in. [Version 0.1](reference/) is retained as a regression fixture.

AgentPort is an independent project. OpenAI does not operate it. Review [host obligations](INTEGRATION.md) before distributing an integration.
