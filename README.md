**English** · [Русский](README.ru.md)

![AgentPort — ChatGPT for local apps](docs/assets/banner.svg)

[![AgentPort 0.8.1 · MIT · Windows, macOS and Linux](docs/assets/badges.svg)](https://github.com/DelureDev/AgentPort/releases/tag/v0.8.1)

**Build a personal AI agent into a desktop app.** AgentPort handles browser sign-in, streamed replies and tool calls in Python, JavaScript, TypeScript and C#. Your app chooses the tools and asks for permission. Each person connects their own eligible ChatGPT plan. No developer API key required.

The stable instructions use 0.8.1. For image analysis, web search and persistent agent sessions, see [testing the 1.0 release candidate](#testing-the-10-release-candidate).

## Get started

| What do you want to do? | Start here |
| --- | --- |
| **Build with AI** | [Turn an idea into an app](#build-with-ai) with Codex, Claude Code or Cursor. No project needed. |
| **Try it first** | [Run a beginner example](docs/QUICKSTART.md). No ChatGPT account needed. |
| **Add it to my app** | [Get the prompt for your AI assistant](docs/BUILD-WITH-AI.md#add-a-feature-to-an-existing-app) or [install the library manually](docs/GUIDE.md#install-the-sdk). |

> **Is my account safe?** Sign in only at `auth.openai.com` in your browser. Never paste passwords, codes or callback links into an app or assistant. A connected app can send data and spend your plan allowance. Only connect apps you trust. [What the app can see](docs/FAQ.md#is-my-chatgpt-account-safe) · [Disconnect](SECURITY.md#disconnect-and-recover)

[Supported computers](docs/QUICKSTART.md#check-your-computer-first) · [Check your plan](#will-my-plan-work) · [Watch the 31-second recording](https://github.com/DelureDev/AgentPort/raw/refs/heads/main/docs/assets/try-offline.mp4) · [See the folder preview](#see-it-in-action) · [FAQ](docs/FAQ.md)

## Build with AI

Create an empty folder called `MyApp`. Open it in a coding assistant that can create files and run programs on your computer. Paste this prompt. For a different idea, use the [customizable prompt and six examples](docs/BUILD-WITH-AI.md#start-with-an-empty-folder).

```text
Build a small desktop app in this empty folder. I want a folder
organizer that suggests where to put files. Choose a supported
language, set it up, run it and give me one command to reopen it.

Use AgentPort for ChatGPT. Read the official project guides first.
https://github.com/DelureDev/AgentPort/blob/main/docs/INTEGRATION.md
https://github.com/DelureDev/AgentPort/blob/main/docs/GUIDE.md
https://github.com/DelureDev/AgentPort/blob/main/examples/first-chat.md
Check my OS and processor. Verify the SDK before installing locally.
https://github.com/DelureDev/AgentPort/releases/tag/v0.8.1

Start with invoice-24.pdf, invoice-25.pdf and beach.jpg as text.
Show a preview and a table of suggested folders. Never scan or move
files. Make a clearly labeled offline preview using sample answers.

For live use, show "Continue with ChatGPT" for browser sign-in.
Show exactly what will go to OpenAI. Explain plan usage and possible
extra credits. Ask separately before sending.
Stream suggestions, show safe errors and include a sign-out button.
Keep the SDK local. Never ask for secrets or callback URLs.

Test the preview, refusal and sign-out with synthetic data.
Leave real sign-in and model requests to me. Stop if verification fails.
```

Expect a window with three sample names and a preview you can try before connecting. Check that declining sends nothing. [Step-by-step guide](docs/BUILD-WITH-AI.md) · [Prompt for an existing app](docs/BUILD-WITH-AI.md#add-a-feature-to-an-existing-app)

## See it in action

This 13-second illustration shows what the file organizer above could look like. The suggestions are sample data. You decide what to do with them.

![Folder preview. After approval, both invoice PDFs are listed under Invoices and beach.jpg under Photos. No files move.](docs/assets/folder-preview.gif)

For a real ChatGPT reply, try the [terminal examples](examples/first-chat.md). The app asks before connecting and again before sending three invented filenames to OpenAI. It never opens or moves those files.

## Try it without signing in

[Download the 31-second screen recording (MP4)](https://github.com/DelureDev/AgentPort/raw/refs/heads/main/docs/assets/try-offline.mp4) · [Read the transcript](examples/README.md#recording-transcript)

The [offline example](docs/QUICKSTART.md) runs a local inventory tool. Say no and the lookup stops. Approve once and it returns **12 pencils**. The recording uses the released Python SDK and sample inventory. No ChatGPT connection or credits are involved.

[Run an automated check](examples/README.md#automated-check) · [See the four language examples](examples/README.md#offline-inventory-examples)

## Choose a language

Prebuilt packages support **Windows x64**, **macOS 11+ on Apple silicon** and **Linux with glibc 2.35+ on x64 or ARM64**. [Check your computer](docs/QUICKSTART.md#check-your-computer-first) before installing. The SDK includes the native runtime, so you can skip building Rust.

[Python](examples/first-chat.md#python) · [JavaScript](examples/first-chat.md#javascript) · [TypeScript](examples/first-chat.md#typescript) · [C#](examples/first-chat.md#c)

[Download the examples ZIP](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip). The walkthroughs fetch the matching package from [the signed release](https://github.com/DelureDev/AgentPort/releases/tag/v0.8.1). We have no registry packages on PyPI, npm or NuGet. [Verify downloads](docs/SIGNING.md) · [Build from source](docs/LOCAL-BUILD.md)

## Will my plan work?

| Account | What we observed |
| --- | --- |
| Personal Plus | [Tested on Windows x64](docs/VERIFICATION.md#historical-031-results) with the 0.3.1 Python SDK. See [0.6.0 results](docs/VERIFICATION.md#historical-060-results) for the latest account check. |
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

## Choose a reasoning level

Use `listModels` to show the levels available for each model in the connected profile. For one `chat` turn or `run`, pass a model and one of its advertised levels. AgentPort keeps the selection through tool calls and resume. Omit the level to use the provider default. [SDK examples and CLI](docs/GUIDE.md#choose-a-reasoning-level) · [Protocol](docs/PROTOCOL.md#reasoning-effort)

If the model offers [Ultra](docs/PROTOCOL.md#ultra), it can split independent questions between two specialists at a time. AgentPort uses `max` for the coordinator and specialists. Specialists have no tools. Each uses one call and extra plan allowance.

## Run a team

Choose the specialists in your app. For example, run an analyst and a critic in parallel, ask a third model to review both findings and have the coordinator deliver one answer. Each member can use a different model, reasoning level and set of instructions. Members start without tools. Grant a reader access to `inventory.stock`, give it one lookup and leave the reviewer without tools. When any member has a grant, every action needs approval, including the coordinator’s. Model requests use the connected user’s plan.

Set per-member limits within the shared budget. After a restart, review the saved work and verify any uncertain operation against the target service before continuing.

[Team examples for all SDKs](docs/TEAMS.md) · [Try the inventory team](examples/team.json) · [Review the tool grants](examples/team-tools.json) · [Roadmap to 1.0](ROADMAP.md)

## Longer agent tasks

Each `run` or explicit resume allows up to 24 hours, 512 tool rounds and 512 calls, plus a final model answer. Defaults remain 120 seconds, 3 rounds and 16 calls. You can limit each model request separately. After three identical batches and results, AgentPort pauses before repeating the same actions.

Follow real events, pause or cancel, and opt into encrypted checkpoints to resume after restarting. If a tool reply is lost, the app must verify the outcome before continuing.

[Build locally](docs/LOCAL-BUILD.md) · [Try the agent demo](examples/README.md#long-running-agent-cli) · [Choose budgets and recover safely](docs/AGENT-RUNS.md). These APIs are included in every 0.8.1 SDK.

## Context, usage and saved chats

[View usage and set budgets](docs/USAGE.md) by task, model and specialist. Read provider counts separately from estimated context fill. Get threshold warnings and opt into local history compaction. In-flight responses can exceed a budget. Save named, encrypted chat snapshots to continue after restart and delete them explicitly when no longer needed.

## Testing the 1.0 release candidate

[AgentPort 1.0.0-rc.1](https://github.com/DelureDev/AgentPort/releases/tag/v1.0.0-rc.1) adds one-shot image inspection, opt-in web search and persistent agent conversations. [Verify the candidate packages](docs/RC-TESTING.md#verify-the-published-candidate) or [build locally](docs/LOCAL-BUILD.md). Use a disposable profile to [try the catalog examples](examples/agent-sessions/README.md) or [test your own app](docs/RC-TESTING.md#exercise-an-application).

The stable downloads above still install 0.8.1. Check [upgrade compatibility](docs/COMPATIBILITY.md), [verification results and limits](docs/VERIFICATION.md#published-release-candidate) and the [roadmap](ROADMAP.md).

## Account and data safety

![The app chooses what to send. AgentPort runs on the computer and connects to OpenAI, optional MCP servers and local storage.](docs/assets/architecture.svg)

- **Sign-in** grants the app identity, email when available and ongoing access. The SDK has no token export method. Closing an app can leave it connected. [How to disconnect](docs/FAQ.md#how-do-i-disconnect)
- **Local execution** means the connector runs on the user's computer. Prompts and relevant tool data go directly to OpenAI. AgentPort operates no backend or telemetry service. Sign-in does not import [ChatGPT conversations](https://developers.openai.com/siwc/token-sharing-open-source).
- **Tools** can act with your OS permissions. Review MCP servers before connecting. Discovery can start a local executable. MCP calls ask by default. Local handlers registered by a host default to allow.

[FAQ](docs/FAQ.md) · [SDK guide](docs/GUIDE.md) · [Documentation](docs/README.md) · [Security](SECURITY.md) · [Test results](docs/VERIFICATION.md) · [MIT license](LICENSE)

AgentPort is independent of OpenAI.
