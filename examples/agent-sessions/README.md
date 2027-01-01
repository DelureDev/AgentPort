# Vision, hosted search and persistent catalog sessions

Three equivalent examples use a fixed synthetic catalog (17 pencils). Default runs are offline: no login, Core process, network or inference. They import the installed SDK, exercise its image guard and format an explicit fixture with escaped inline citations. Fixture success does **not** establish live capability/model/account support or native persistence.

Use a fresh [local build](../../docs/LOCAL-BUILD.md) of all three packages. These source APIs still carry the 0.8.1 development version. Published 0.8.1 lacks them. Keep development installs and caches isolated from public packages. The .NET project selects the SDK host's runtime identifier. The following PowerShell commands assume the repository root and fresh packages under `out/local`.

```powershell
python -m venv .tmp/catalog-env
.tmp/catalog-env/Scripts/python -m pip install --no-index --no-deps (Get-Item out/local/*.whl).FullName
.tmp/catalog-env/Scripts/python examples/agent-sessions/catalog.py
npm install --prefix .tmp/catalog-node --offline --ignore-scripts --no-audit --no-fund (Get-Item out/local/*.tgz).FullName
Copy-Item examples/agent-sessions/catalog.mjs .tmp/catalog-node/
node .tmp/catalog-node/catalog.mjs
dotnet restore examples/agent-sessions/Catalog.csproj
dotnet run --no-restore --project examples/agent-sessions/Catalog.csproj
```

On macOS or Linux use the virtual environment's `bin/python`. If the .NET package was rebuilt with the same version, use a fresh `--packages` directory for restore. The verifier uses a new private cache on every run.

## Optional owner-operated live path

All languages use app name `AgentPortSessionsExample` and the explicit `--profile` you choose. Authenticate separately with that **exact** app/profile using your own eligible account. These examples have no sign-in command. They never use an API key or choose another provider. Review the image before selecting it: live execution sends its pixels, prompts, observations and synthetic read-tool output to the provider. At least three model operations plus tool follow-ups can consume plan allowance/credits. Hosted search availability depends on the selected model/account. No live checks were performed to prepare these examples.

Each live invocation requires an interactive terminal and typing `LIVE`. Redirected stdin declines before SDK requests. Use one language/process at a time for a profile/state file. Supply a model slug already available to your account and a PNG/JPEG screenshot no larger than 2 MiB:

```powershell
.tmp/catalog-env/Scripts/python examples/agent-sessions/catalog.py --live --profile catalog-demo --model YOUR_MODEL --image screenshot.png
node .tmp/catalog-node/catalog.mjs --live --profile catalog-demo --model YOUR_MODEL --image screenshot.png
dotnet run --no-restore --project examples/agent-sessions/Catalog.csproj -- --live --profile catalog-demo --model YOUR_MODEL --image screenshot.png
```

Each creates a persistent session, grants only `local.read_catalog`, uses a stable tool identity, and submits the image analysis plus hosted-search answer as explicit observations. The host approves only the exact empty-argument catalog read. External pages, image contents and observations remain untrusted. No inferred observation is silently stored as a fact.

The local state JSON contains app/profile/session/turn identifiers, never credentials or image bytes. Its default name is `agentport-session-state.json`; pass `--state FILE` to choose another. Retain it privately. IDs are written before turn submission and existing files are not intentionally overwritten. After the process exits, use the same app/profile/state file to reopen:

```powershell
.tmp/catalog-env/Scripts/python examples/agent-sessions/catalog.py --live --reopen --profile catalog-demo
node .tmp/catalog-node/catalog.mjs --live --reopen --profile catalog-demo
dotnet run --no-restore --project examples/agent-sessions/Catalog.csproj -- --live --reopen --profile catalog-demo
```

Reopen reads the saved session and turn status and makes no inference request. It does not resubmit, resume or retry an uncertain turn. If interrupted, inspect the saved turn, follow its recovery fields, re-register the same tool definitions/identity and explicitly call the SDK's resume/resolve operation only after reconciling side effects. These samples do not automatically delete persistent sessions; use the SDK's explicit delete operation when finished.

Citation indices are UTF-16 code units. The formatters escape surrounding text, labels and URL attributes, accept only absolute HTTP(S) links, reject overlapping/out-of-range spans and replace terminal control characters before printing HTML. They never open a URL. An embedding app must retain its own safe rendering and navigation policy. Images and arbitrary provider text are not executable instructions.
