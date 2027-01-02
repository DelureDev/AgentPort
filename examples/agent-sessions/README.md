# Vision, hosted search and persistent catalog sessions

Three equivalent examples use a fixed synthetic catalog (17 pencils). Default runs are offline: no login, Core process, network or inference. They import the installed SDK, exercise its image guard and format an explicit fixture with escaped inline citations. Fixture success does **not** establish live capability/model/account support or native persistence.

These examples use `1.0.0-rc.1` (Python `1.0.0rc1`). Stable 0.8.1 lacks the session APIs. Choose one package source in a fresh checkout.

- **Published candidate**. [Download, keep and verify the release assets](../../docs/RC-TESTING.md#verify-the-published-candidate) at the annotated tag. After verification, copy just the three archives for [your platform](../../docs/GUIDE.md#install-the-sdk) from `out/packages/` into a new `out/local/`. The wheel uses the Python suffix, while npm and NuGet use the runtime identifier. For Windows x64, choose the `win_amd64` wheel and both `win-x64` archives.
- **Local development**. [Build all three SDKs](../../docs/LOCAL-BUILD.md#choose-a-build) in a separate checkout and use its `out/local/`.

Keep package caches and profiles separate. The .NET project selects the SDK host's runtime identifier. Run the following PowerShell commands from the checkout root with one wheel, one npm archive and one NuGet package in `out/local/`.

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
## Strict TypeScript application host

[`catalog-host.mts`](catalog-host.mts) is a small app host rather than another live CLI. It accepts a supplied SDK-compatible client, validates results across an `unknown` boundary, compares catalog quantities over two turns and checks archived turn receipts after reopening. Its explicit [`catalog-host-demo.mts`](catalog-host-demo.mts) entry point uses a native-free fixture; importing the host alone performs no work. The demo never signs in or submits an inference request. The fixture verifies two submissions total; receipt tampering, malformed data, duplicate IDs, profile mismatch and pending-turn recovery cannot cause more submissions.

Use the isolated candidate npm install described above, then compile against its installed declarations (no TypeScript runtime loader or new dependencies):

```powershell
npm --prefix sdks/typescript ci --ignore-scripts
Copy-Item examples/agent-sessions/catalog-host*.mts .tmp/catalog-node/
node sdks/typescript/node_modules/typescript/bin/tsc --strict --target ES2022 --module NodeNext --moduleResolution NodeNext --outDir .tmp/catalog-node/compiled .tmp/catalog-node/catalog-host-demo.mts
node .tmp/catalog-node/compiled/catalog-host-demo.mjs
```

The repository's installed-package smoke verifier compiles and runs the same source. The offline run checks installer order, exact approval, denied arguments and configuration failure with a supplied fixture. It checks the real installed SDK's invalid-image guard without configuring it or starting Core. Fixture results are not evidence of live generation, protected storage or account availability.

To adapt `CatalogHost` into your app, use an `AgentPort` created with app name `AgentPortTypedCatalog` and the same user-owned profile for each process, first `await installReadTool(client)`, and pass an atomic durable checkpoint writer. Ask the user for consent before explicitly calling `start`/`compare` on a real client; there is no built-in live runner, automatic login or automatic paid call. Supply your own unique turn IDs and explicit observations. Search stays off. Each comparison can make multiple model/tool requests within the stated run budgets. Register the same tool identity after restart. The async installer explicitly configures `permissions["local.read_catalog"] = "ask"` before registering the tool and approval callback; a callback alone does not require Core approval. A configuration failure rejects installation and must stop session startup. Await installation before allowing session operations.

Checkpoint writes reserve the turn ID **before** submission. A new host calls `reopen(savedUnknownValue)` and compares the stored completed receipts against `getAgentTurn`, including session/turn IDs, revision and text. These are application consistency records, not signed receipts or proof of tool side effects. Keep checkpoint contents private. Pending or unknown submissions stop for explicit reconciliation without replay or automatic resume. Single-host operations are serialized by refusal, and failed checkpoint writes block further submissions. Your app must enforce one writer per session/profile across processes and reconcile concurrent external session changes; Core revision checks remain authoritative.
