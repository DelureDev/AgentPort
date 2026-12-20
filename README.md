![AgentPort — ChatGPT for local apps](docs/assets/banner.svg)

[![0.3.1 Public Beta · MIT · Windows, macOS and Linux](docs/assets/badges.svg)](https://github.com/DelureDev/AgentPort/releases/tag/v0.3.1)

**Add ChatGPT to a desktop app or script using each person's own eligible plan.** AgentPort is a developer toolkit for Python, JavaScript, TypeScript and C#. It handles browser sign-in, session refresh, streaming and optional tools. The SDK includes a local Rust executable. You don't need a developer API key, a relay server or a Rust compiler.

[Watch the demo](#see-it-in-action) · [Run an example](#get-started) · [Build with AI](#build-with-ai) · [Check your plan](#will-my-plan-work)

> **Is my account safe?** You sign in at `auth.openai.com` in your browser. Never give an app your password, a code or a callback link. A connected app can send data to OpenAI and spend your plan allowance. Only connect apps you trust. [See the permissions](docs/FAQ.md#is-my-chatgpt-account-safe) · [Disconnect](SECURITY.md#disconnect-and-recover)

## See it in action

Imagine a file organizer that asks before sending three filenames to ChatGPT. You review the suggested folders before anything moves.

![Illustration. After approval, both invoice PDFs go on the proposed Invoices list and beach.jpg goes on the Photos list. No files move.](docs/assets/folder-preview.gif)

This 13-second illustration uses a sample answer. The [runnable terminal examples](examples/first-chat.md) stream a real answer after consent. They use invented names and never open or move your files.

## Get started

Choose a language for the same folder suggestion task. Each guide starts with installation and ends with sign-out.

[**Python**](examples/first-chat.md#python) · [**JavaScript**](examples/first-chat.md#javascript) · [**TypeScript**](examples/first-chat.md#typescript) · [**C#**](examples/first-chat.md#c)

Use a fresh checkout for the examples. [Download the project ZIP](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip) or run the following.

```sh
git clone https://github.com/DelureDev/AgentPort.git
cd AgentPort
```

**Python on Windows** · Run in PowerShell with Python 3.13 installed. [macOS and Linux commands](examples/first-chat.md#python)

```powershell
py -3.13 -m venv .tmp/first-chat-venv
.\.tmp\first-chat-venv\Scripts\python.exe -m pip install --no-deps -r examples/requirements.txt
.\.tmp\first-chat-venv\Scripts\python.exe examples/first_chat.py
```

The installer checks the wheel against a pinned SHA-256 digest. The example asks before browser sign-in and again before using your plan. Press Enter to decline. To disconnect, rerun the last command with `--sign-out`.

[Signed SDK downloads](https://github.com/DelureDev/AgentPort/releases/tag/v0.3.1) cover Windows x64, Apple Silicon macOS and glibc Linux x64 and ARM64. [Verify the release](docs/SIGNING.md) or [build locally](docs/LOCAL-BUILD.md). We have no registry packages on PyPI, npm or NuGet.

## Build with AI

Copy this prompt into Codex, Claude Code, Cursor or your coding assistant. Add the feature you want to build.

```text
Add AgentPort to my local app. Start with one read-only feature.
Read https://github.com/DelureDev/AgentPort and docs/INTEGRATION.md.
Use the verified SDK for my language and platform from the official release.
Show what will go to OpenAI and explain plan usage and possible extra credits.
Ask separately before browser sign-in and before using my plan.
Stream the answer, show safe errors and provide a visible sign-out action.
Never collect passwords, tokens or callback URLs. Keep the SDK in the local app.
Test with synthetic data offline. Leave real login and model requests to me.
```

[Choose a feature and check the integration](docs/BUILD-WITH-AI.md)

## Will my plan work?

| Account | What we observed |
| --- | --- |
| Personal Plus | [Maintainer test passed](docs/VERIFICATION.md#results) on Windows x64 with Python. The earlier 0.3.1 build used the same runtime sources. |
| Personal Free | One trial could not grant plan usage. Availability can change. |
| Managed workspace | One trial was blocked by the organization. An administrator may need to allow the integration. |
| Personal Pro and other plans | No verified result from this project yet. |

The consent screen determines access for your app, workspace and region. Model availability varies. Requests can use extra credits if enabled. [Review usage settings](https://chatgpt.com/settings/usage) · [Troubleshoot access](docs/FAQ.md#which-plan-workspace-and-model-will-work)

## What can you build?

| App idea | First feature to try |
| --- | --- |
| File organizer | Suggest folders from a list of selected filenames. |
| Spreadsheet assistant | Explain a formula using only the cells you approve. |
| Game companion | Compare two character builds from exported stats. |
| Document reader | Turn a selected passage into a checklist. |
| Desktop assistant | Look up stock through an approved [MCP tool](docs/MCP.md). |
| Personal knowledge base | Answer a question using notes you explicitly select. |

You build the interface and decide which data and actions to expose. Each person must connect their own eligible account. Sharing one subscription through a backend, reselling access or putting plan usage behind a paywall falls outside this integration. [Host responsibilities](docs/INTEGRATION.md) · [OpenAI's terms](https://openai.com/policies/sign-in-with-chatgpt-terms/)

## Try it without signing in

**Offline MCP check** · With Node 22+ and Python 3.11+, download the verified Python SDK once, then run the test locally.

```sh
node scripts/get_sdk.mjs python
python scripts/check_live.py --offline
```

The local inventory server refuses an unapproved lookup and returns **12 pencils** after approval. This tests tool permissions without a model request. [Run all four offline examples](examples/README.md)

## Account and data safety

![The app chooses what to send. AgentPort runs on the computer and connects to OpenAI, optional MCP servers and local storage.](docs/assets/architecture.svg)

- **Sign-in** grants the app identity, email when available and ongoing access. The SDK has no token export method. Closing an app can leave it connected. [How to disconnect](docs/FAQ.md#how-do-i-disconnect)
- **Local execution** means the connector runs on the user's computer. Prompts and relevant tool data go directly to OpenAI. AgentPort operates no backend or telemetry service. Sign-in does not import [ChatGPT conversations](https://developers.openai.com/siwc/token-sharing-open-source).
- **Tools** can act with your OS permissions. Review MCP servers before connecting. Discovery can start a local executable. MCP calls ask by default. Local handlers registered by a host default to allow.

[FAQ](docs/FAQ.md) · [SDK guide](docs/GUIDE.md) · [Documentation](docs/README.md) · [Security](SECURITY.md) · [Test results](docs/VERIFICATION.md) · [MIT license](LICENSE)

AgentPort is independent of OpenAI.
