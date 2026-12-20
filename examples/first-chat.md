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

The commands below start at the repository root in PowerShell on Windows x64.
Use Python 3.11+, Node 22+, or .NET SDK 8 for your chosen language. Release SDKs
include their native executable and need no Rust installation. Downloads need
network access. Run the example in an interactive terminal after installation.
For other platforms use the archive selected by the helper and its matching RID.
For source builds see [LOCAL-BUILD](../docs/LOCAL-BUILD.md) and run
`python scripts/build_local.py --sdk python`, `--sdk node` or `--sdk dotnet`.
Source-build output is under `out/local`.

## Python

Install the pinned, hash-checked platform wheel in a clean virtual environment.

```powershell
python -m venv .tmp/first-chat-venv
.\.tmp\first-chat-venv\Scripts\python.exe -m pip install --no-index --no-deps --only-binary=:all: --require-hashes -r examples/requirements.txt
.\.tmp\first-chat-venv\Scripts\python.exe examples/first_chat.py
```

To disconnect later run the same interpreter with `examples/first_chat.py --sign-out`.

## JavaScript

Download the verified SDK, then create a consumer directory under the ignored `.tmp/`
directory. Keep the example beside its installed package so Node resolves the import.

```powershell
node scripts/get_sdk.mjs node
$firstChatRepo = $PWD.Path
$firstChatNode = Join-Path $firstChatRepo ('.tmp/agentport-first-chat-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $firstChatNode | Out-Null
Copy-Item examples/first_chat.mjs, examples/first_chat.mts $firstChatNode
Set-Location $firstChatNode
npm install --ignore-scripts --offline --no-audit --no-fund "$firstChatRepo/out/packages/agentport-connector-0.3.1-win-x64.tgz"
node first_chat.mjs
```

To disconnect later run `node first_chat.mjs --sign-out` from that directory.

## TypeScript

Continue in the JavaScript consumer directory. Install the compiler and Node
declarations, compile the standalone TypeScript source and run the emitted module.
The development-tool installation can require network access.

```powershell
npm install --save-dev --ignore-scripts --no-audit --no-fund typescript @types/node
npx --no-install tsc --strict --types node --target ES2022 --module NodeNext --moduleResolution NodeNext --outDir compiled first_chat.mts
node compiled/first_chat.mjs
```

To disconnect later run `node compiled/first_chat.mjs --sign-out`.

## C#

Start at the repository root. Download the verified SDK and create a console
project under the ignored `.tmp/` folder. The explicit local package source also applies
to restore. `--no-restore` prevents a later implicit source substitution.

```powershell
node scripts/get_sdk.mjs dotnet
$firstChatRepo = $PWD.Path
$firstChatDotnet = Join-Path $firstChatRepo ('.tmp/agentport-first-chat-' + [guid]::NewGuid().ToString('N'))
dotnet new console --framework net8.0 --no-restore --output $firstChatDotnet
Copy-Item examples/FirstChat.cs (Join-Path $firstChatDotnet Program.cs)
Set-Location $firstChatDotnet
dotnet add package AgentPort.win-x64 --version 0.3.1 --no-restore
dotnet restore --source "$firstChatRepo/out/packages"
dotnet run --no-restore
```

To disconnect later run `dotnet run --no-restore -- --sign-out`.

For an account-free demonstration, use the [offline inventory examples](README.md).

