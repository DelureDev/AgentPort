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

New to terminals or ZIP downloads? Follow the [beginner quickstart](../docs/QUICKSTART.md) for OS-specific folder paths, architecture checks and troubleshooting.

[Download the current examples](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip) and extract them, or clone the repository. Open a terminal in the folder containing `examples` and `scripts`. The original `v0.3.1` source snapshot predates these examples. The [v0.3.1 SDK downloads](https://github.com/DelureDev/AgentPort/releases/tag/v0.3.1) include the Rust runtime.

Check architecture before installing. This release supports Windows x64, macOS 11+ ARM64 and Linux glibc 2.35+ x64 or ARM64. Use a matching native 64-bit runtime. Windows ARM64, Intel Macs and Alpine/musl are unsupported. Linux saved sign-in needs an unlocked Secret Service. See the [platform checks](../docs/QUICKSTART.md#check-your-computer-first). Internet access and a desktop browser are required. Review the code and [release verification options](../docs/SIGNING.md). Stop if a command fails or verification reports a mismatch.

## Python

[Download and extract current main](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip), then open a terminal in the folder containing `examples` and `scripts`. See [exact folder steps](../docs/QUICKSTART.md#get-python-and-the-example). Before installing, check [OS and architecture](../docs/QUICKSTART.md#check-your-computer-first). Windows x64, macOS 11+ ARM64 and Linux glibc 2.35+ x64/ARM64 are supported.

Install [Python](https://www.python.org/downloads/) 3.10+ with `venv` and pip. The Windows commands use Python 3.13. Check `py -3.13 --version` and `py -3.13 -m pip --version` on Windows, or `python3 --version` and `python3 -m pip --version` on macOS/Linux. See the [runtime architecture check](../docs/QUICKSTART.md#get-python-and-the-example) before continuing. This route needs no Node.js or Rust.

The [requirements file](requirements.txt) pins official 0.3.1 wheels and their SHA-256 hashes. pip checks the downloaded bytes automatically and skips other platforms. **pip does not independently verify the release signature.** The pins came from the signed manifest and depend on your trust in this checkout. For independent signature verification use [the signing guide](../docs/SIGNING.md) first. That optional route has separate tooling. Start with a new virtual environment and run each command only after the previous one succeeds.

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

The install should report `Successfully installed agentport-0.3.1`. The run prints a notice and, for a fresh profile, a question ending in `[y/N]`. No activation is needed. If `.tmp/first-chat-venv` already exists, use a fresh checkout instead of overwriting it. [Read the Python example](first_chat.py).

Press Enter or type `n` at the first question to see `Declined. No sign-in or model request made.` Only `y` approves. After sign-in, declining the second question prints `Declined. No model request made.` Closing the app preserves sign-in. [Sign out and remove the example](../docs/QUICKSTART.md#remove-the-example) when finished.

## JavaScript

[Download and extract current main](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip) and open the repository root containing `examples` and `scripts`. Follow the [folder steps](../docs/QUICKSTART.md#get-python-and-the-example). Check [platform and architecture](../docs/QUICKSTART.md#check-your-computer-first) before installing [Node.js](https://nodejs.org/en/download) 22+ and npm. Supported targets are Windows x64, macOS 11+ ARM64 and Linux glibc 2.35+ x64/ARM64.

Check `node --version` and `npm --version`. Require Node.js 22+ and npm. The helper verifies the signed manifest and your archive before printing an installation command. **Run the exact npm command it prints** in the repository root. This installs the SDK under `examples/node_modules` without running package scripts.

```sh
node scripts/get_sdk.mjs node
```

After the printed install command succeeds, run [the JavaScript example](first_chat.mjs).

```sh
node examples/first_chat.mjs
```

Disconnect with `node examples/first_chat.mjs --sign-out`.

## TypeScript

[Download and extract current main](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip) and open the repository root containing `examples` and `scripts`. Follow the [folder steps](../docs/QUICKSTART.md#get-python-and-the-example). Check [platform and architecture](../docs/QUICKSTART.md#check-your-computer-first) before installing [Node.js](https://nodejs.org/en/download) 24 and npm. Supported targets are Windows x64, macOS 11+ ARM64 and Linux glibc 2.35+ x64/ARM64.

Check `node --version` for v24 and `npm --version`. Use Node.js 24 for direct execution of this [TypeScript module](first_chat.mts). Download the JavaScript and TypeScript SDK with the command below. **Run the npm command printed by the helper** from the same directory. Skip installation if you already completed the JavaScript steps.

```sh
node scripts/get_sdk.mjs node
```

```sh
node examples/first_chat.mts
```

Disconnect with `node examples/first_chat.mts --sign-out`. The direct run strips types. The [SDK guide](../docs/GUIDE.md#javascript-and-typescript) also covers compiled projects.

## C#

[Download and extract current main](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip) and open the repository root containing `examples` and `scripts`. Follow the [folder steps](../docs/QUICKSTART.md#get-python-and-the-example). Check [platform and architecture](../docs/QUICKSTART.md#check-your-computer-first) before installing [.NET SDK](https://dotnet.microsoft.com/download/dotnet/8.0) 8.0.x and [Node.js](https://nodejs.org/en/download) 22+. Supported targets are Windows x64, macOS 11+ ARM64 and Linux glibc 2.35+ x64/ARM64.

Check `dotnet --list-sdks` for 8.0.x and `node --version` for 22+. Node.js is used for verification. The [console project](FirstChat.csproj) compiles [FirstChat.cs](FirstChat.cs) for the local runtime and uses an isolated package directory. The second command below is the restore command printed by the helper. Run it once.

```sh
node scripts/get_sdk.mjs dotnet
dotnet restore examples/FirstChat.csproj --source ./out/packages
dotnet run --project examples/FirstChat.csproj --no-restore
```

Disconnect with `dotnet run --project examples/FirstChat.csproj --no-restore -- --sign-out`. For a project of your own, use the [NuGet instructions](../docs/GUIDE.md#c-and-net).

## What to expect

Press Enter or type `n` at either `[y/N]` question to decline safely. Only `y` approves. No browser opens when you decline sign-in. An existing connection skips that question, but still requires approval before model use.

If you choose to sign in, confirm `auth.openai.com` and the app name **First folder suggestions** in your browser. The example prints the entire prompt and waits for a separate decision before sending it. A possible reply is shown below.

```text
invoice-24.pdf  →  Invoices
invoice-25.pdf  →  Invoices
beach.jpg       →  Photos
```

The terminal shows suggestions only. If sign-in or model use is refused, check [plan access](../README.md#will-my-plan-work) and [safe error codes](../docs/FAQ.md#troubleshooting). You can also run the [offline MCP check](../README.md#try-it-without-signing-in) or [build an SDK from source](../docs/LOCAL-BUILD.md).

**Got a reply?** Add the feature to your own project with [Python](../docs/GUIDE.md#python), [JavaScript or TypeScript](../docs/GUIDE.md#javascript-and-typescript), [C#](../docs/GUIDE.md#c-and-net) or [a prompt for your coding assistant](../docs/BUILD-WITH-AI.md#add-a-feature-to-an-existing-app).

## Remove local example files

Run your language's `--sign-out` command above before removing its runtime or
packages. Expect `Session state signed-out` and inspect warnings about remote
revocation. Run the example again and decline sign-in to check it no longer uses
a saved connection. See the [complete sign-out and removal steps](../docs/QUICKSTART.md#remove-the-example).
No live model request is needed for that check.

Close the program. In your file manager remove only the example files you created
inside this checkout. Python uses `.tmp/first-chat-venv`. JavaScript and TypeScript
use `examples/node_modules` and may create `examples/package-lock.json`. C# uses
`.tmp/first-chat-packages`, `examples/bin` and `examples/obj`. The download helper
uses `out/packages` and `out/proofs`, which may also be used by other work. Keep
shared folders and any file you did not create for this trial. Removing these
files does not sign you out, erase provider data or remove the remaining profile
registration and protected key. Never delete all AgentPort profiles or clear your
OS credential store as example cleanup.
