# First ChatGPT conversation

These runnable examples stream folder suggestions for `invoice-24.pdf`,
`invoice-25.pdf` and `beach.jpg`. The names are synthetic. They never open files,
move files, register tools or configure external servers. Suggestions vary.

Use your own eligible ChatGPT plan. Workspace and regional restrictions apply.
Before connecting, read the [privacy guidance](../docs/FAQ.md#what-leaves-my-computer),
[revocation guidance](../SECURITY.md#disconnect-and-recover) and
[usage settings](https://chatgpt.com/settings/usage).
Connecting opens OpenAI in your browser and grants the local app identity and
ongoing access. The model request sends the three names to OpenAI, consumes your
plan allowance and may spend extra credits if enabled. Never enter passwords,
codes, tokens or callback URLs into these programs.

Each example asks for explicit consent before sign-in and again before model use.
Only `y` approves. Redirected input or output declines automatically. The programs
print session warnings and safe error codes. They close the SDK on completion or
errors. Closing leaves the session active. Run the same program with `--sign-out`
to disconnect its `first-chat-example` profile, or revoke access in ChatGPT settings.
The four examples share that profile. An existing connection skips the sign-in
prompt and still requires model-use consent.

## Before you start

[Download the current examples](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip) and extract them, or clone the repository. Open a terminal in the folder containing `examples` and `scripts`. The original `v0.3.1` source snapshot predates these examples. The [v0.3.1 SDK downloads](https://github.com/DelureDev/AgentPort/releases/tag/v0.3.1) include the Rust runtime.

Use a [supported platform](../docs/GUIDE.md#install-the-sdk). Internet access is needed for downloads and ChatGPT. Check the [release signature](../docs/SIGNING.md) and review the code before running it. Stop if a command fails or verification reports a mismatch.

## Python

Use Python 3.10+ with `venv` and pip. This route needs no Node.js or Rust. The [requirements file](requirements.txt) selects an official wheel for the current host and enforces the SHA-256 digest from the signed manifest. pip skips other platforms. Start with a new virtual environment.

**Windows PowerShell** with the Python 3.13 launcher

```powershell
py -3.13 -m venv .tmp/first-chat-venv
.\.tmp\first-chat-venv\Scripts\python.exe -m pip install --no-deps -r examples/requirements.txt
.\.tmp\first-chat-venv\Scripts\python.exe examples/first_chat.py
```

**macOS or Linux**

```sh
python3 -m venv .tmp/first-chat-venv
.tmp/first-chat-venv/bin/python -m pip install --no-deps -r examples/requirements.txt
.tmp/first-chat-venv/bin/python examples/first_chat.py
```

[Read the Python example](first_chat.py). To disconnect, add `--sign-out` to the last command.

## JavaScript

Use Node.js 22+ and npm. The helper verifies the signed manifest and your archive before printing an installation command. **Run the exact npm command it prints** in the repository root. This installs the SDK under `examples/node_modules` without running package scripts.

```sh
node scripts/get_sdk.mjs node
```

After the printed install command succeeds, run [the JavaScript example](first_chat.mjs).

```sh
node examples/first_chat.mjs
```

Disconnect with `node examples/first_chat.mjs --sign-out`.

## TypeScript

Use Node.js 24 for direct execution of this [TypeScript module](first_chat.mts). Download the JavaScript and TypeScript SDK with the command below. **Run the npm command printed by the helper** from the same directory. Skip installation if you already completed the JavaScript steps.

```sh
node scripts/get_sdk.mjs node
```

```sh
node examples/first_chat.mts
```

Disconnect with `node examples/first_chat.mts --sign-out`. The direct run strips types. The [SDK guide](../docs/GUIDE.md#javascript-and-typescript) also covers compiled projects.

## C#

Use .NET SDK 8.0.x and Node.js 22+ for verification. The [console project](FirstChat.csproj) compiles [FirstChat.cs](FirstChat.cs) for the local runtime and uses an isolated package directory. The second command below is the restore command printed by the helper. Run it once.

```sh
node scripts/get_sdk.mjs dotnet
dotnet restore examples/FirstChat.csproj --source ./out/packages
dotnet run --project examples/FirstChat.csproj --no-restore
```

Disconnect with `dotnet run --project examples/FirstChat.csproj --no-restore -- --sign-out`. For a project of your own, use the [NuGet instructions](../docs/GUIDE.md#c-and-net).

## What to expect

Confirm the app name **First folder suggestions** in your browser. The example prints the entire prompt and waits for a separate decision before sending it. A possible reply is shown below.

```text
invoice-24.pdf  →  Invoices
invoice-25.pdf  →  Invoices
beach.jpg       →  Photos
```

The terminal shows suggestions only. If sign-in or model use is refused, check [plan access](../README.md#will-my-plan-work) and [safe error codes](../docs/FAQ.md#troubleshooting). You can also run the [offline MCP check](../README.md#try-it-without-signing-in) or [build an SDK from source](../docs/LOCAL-BUILD.md).

