# Integrate AgentPort

[Overview](../README.md) · [FAQ](FAQ.md) · [Host checklist](INTEGRATION.md) · [Security](../SECURITY.md)

## Test the development APIs

Use a [local build](LOCAL-BUILD.md) in a separate environment. Check the [feature flags](CAPABILITIES.md), then pick [one-shot inspection](VISION.md), [isolated research](WEB-SEARCH.md) or an [agent conversation](AGENT-SESSIONS.md). The published 0.8.1 packages lack these optional methods. After installing the development wheel, run `python -m agentport doctor` for a signed-out check. It uses a fresh profile and does not infer account eligibility.

## Install the SDK

**New here?** Follow the [quickstart](QUICKSTART.md) or one [complete language example](../examples/first-chat.md). For an existing app, install the SDK in that app as described below. Ask your coding assistant to integrate it there and follow the [host checklist](INTEGRATION.md).

Prebuilt packages support Windows x64, macOS ARM64 and Linux glibc 2.35+ x64 or ARM64. You need Python 3.10+, Node.js 22+ or .NET 8+, depending on your app. Check the platform table below before downloading. Browser-only apps need a supported local desktop component.

The [GitHub release](https://github.com/DelureDev/AgentPort/releases/tag/v0.8.1) includes the native runtime. The project has no PyPI, npm or NuGet registry release. Avoid CI artifacts and third-party mirrors.

Use two neighboring folders, a trusted checkout named `AgentPort` and your app named `MyApp`. In the commands below, `cd ../MyApp` means leave the checkout and enter your app. If your folders differ, adjust the paths. Start each SDK walkthrough in `AgentPort`. If you extracted the [project ZIP](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip), rename its inner `AgentPort-main` folder to `AgentPort` for these commands. Keep your app in its own folder.

```text
workspace/
  AgentPort/
  MyApp/
```

The download helper needs Node.js 22+. It verifies the signature, approved manifest and source commit, checks the package and checksum file, then saves them in `AgentPort/out/packages` and the proofs in `AgentPort/out/proofs`. It never installs or runs a download. **The helper prints a command for the bundled examples.** For your own app, follow the commands below instead. If verification fails or the helper reports an unexpected file, stop. You can also [verify files manually](SIGNING.md).

For a source build, follow [Build for this computer](LOCAL-BUILD.md) from `AgentPort`, then replace `../AgentPort/out/packages` with `../AgentPort/out/local` in your app's install command. Do not use the example's requirements file to install into your app.

The chat snippets require informed consent, open the system browser when needed and can consume plan allowance and extra credits. [Try an offline example first](../examples/README.md).

| System and runtime architecture | RID | Python wheel suffix | Protected storage |
| --- | --- | --- | --- |
| Windows x64 | `win-x64` | `win_amd64` | Credential Manager |
| macOS 11+ ARM64 | `osx-arm64` | `macosx_11_0_arm64` | Keychain |
| Linux glibc 2.35+ x64 | `linux-x64` | `manylinux_2_35_x86_64` | Secret Service |
| Linux glibc 2.35+ ARM64 | `linux-arm64` | `manylinux_2_35_aarch64` | Secret Service |

Use a native runtime on a supported desktop with a system browser. macOS Intel, Windows ARM64, 32-bit processes, Alpine/musl, mobile, browsers and serverless platforms are outside this release. The OS version must also support the chosen language runtime. Linux persistence requires an unlocked Secret Service session. Platform policy may require signed software. These builds do not carry a publisher code signature or Apple notarization. Follow your OS policy.

Each SDK archive includes only its target binary. Replace `win-x64` in the npm and NuGet examples with your deployment RID. Python picks the compatible wheel from the directory.

### Python

From `AgentPort`, download the wheel. Use a fresh checkout with just the verified download in its package folder. Run the next block once. If `MyApp` already has a virtual environment, use its Python and skip creating `.venv`.

```sh
node scripts/get_sdk.mjs python
cd ../MyApp
```

On Windows, run from `MyApp`.

```powershell
py -3.13 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --no-index --no-deps --only-binary=:all: --find-links ../AgentPort/out/packages agentport==0.8.1
```

On macOS or Linux, run from `MyApp`.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install --no-index --no-deps --only-binary=:all: --find-links ../AgentPort/out/packages agentport==0.8.1
```

Run your app with the same environment's Python. When the folders are elsewhere, replace `../AgentPort/out/packages` with the full path in quotes.

[Run a Python example](../examples/first-chat.md#python) or [review the SDK](../sdks/python/README.md). A regular virtual environment with Python 3.10+ is enough. The Windows example assumes the Python 3.13 launcher. Cancellation uses `asyncio.Task.cancel()`. Register a callback with `client.on_text(handler)`.

### JavaScript and TypeScript

The following commands assume `MyApp` already has a `package.json`. If starting from an empty folder, run `npm init -y` there first. Return to `AgentPort` before running this block. Replace `win-x64` with your platform's RID from the table.

```sh
node scripts/get_sdk.mjs node
cd ../MyApp
npm install --ignore-scripts --offline --no-audit --no-fund ../AgentPort/out/packages/agentport-connector-0.8.1-win-x64.tgz
```

The offline command requires the other dependencies your app needs to be available locally. npm records the archive path in your project. Keep the verified archive available at that path for future installs.

Use a Node 22+ ES module. TypeScript users get declarations from the same archive. In Electron, keep the SDK in a trusted main process and ship the executable outside ASAR. Do not expose a generic IPC bridge to web content.

Run the [JavaScript](../examples/first-chat.md#javascript) or [TypeScript](../examples/first-chat.md#typescript) example. The [Node SDK](../sdks/typescript/README.md) includes type declarations. For compilation use NodeNext modules, Node type declarations and an ES2022 target.

### C# and .NET

This example assumes the `.csproj` file is in `MyApp`. For a new empty folder run `dotnet new console` there first. Return to `AgentPort` before running this block. Replace `win-x64` with your platform's RID.

```sh
node scripts/get_sdk.mjs dotnet
cd ../MyApp
dotnet add package AgentPort.win-x64 --version 0.8.1 --source ../AgentPort/out/packages
```

If your project file is in a subfolder, run the last command beside that file and adjust the relative package path. For a future restore on a fresh machine, supply the verified folder as a package source alongside any other sources your project requires.

[Run the C# example](../examples/first-chat.md#c) or [review the SDK](../sdks/dotnet/README.md). It asks separately for sign-in and model use. Subscribe to `client.OnText` to receive text as it arrives.

The NuGet package supplies RID-specific native assets. Use normal directory deployment with the executable and library on disk. Single-file and Native AOT publishing are unverified. Keep native assets executable and restrict write access to trusted installers.

## Manage a connection

1. Use your actual app name and a stable, opaque local profile ID. The default profile is `default`. A profile holds one registration and one verified identity. Use separate profiles for separate accounts. Run one client at a time for a profile.
2. Start with the session query. Show the account and any warning. Ask the user before invoking browser sign-in. A successful browser redirect only indicates that the callback arrived. Check the returned state in the app.
3. Enable model use only for `connected`. Offer sign-in for `signed-out` or `reauth-required`. For `signed-in-no-plan`, explain the missing permission and offer a user-initiated consent retry.
4. List models for the connected account. Use a returned `slug` or omit `model` to select the first visible model. Do not assume a particular model or workspace is available.
5. Serialize operations. Cancellation and sign-out can interrupt an active turn. Wait for in-flight work to settle. Refrain from automatic retries, especially after tool execution. Handle the [safe error codes](FAQ.md#troubleshooting).
6. Call `clear` to clear the active chat. Delete any [saved chats](USAGE.md#saved-chats) separately. Closing releases the profile lock while preserving any protected registration. Invoke `sign_out`, `signOut` or `SignOutAsync` to retire the local grant and request revocation. Check warnings and offer [manual disconnection](../SECURITY.md#disconnect-and-recover).

## Choose a reasoning level

In 0.8.1, refresh the model picker after connecting or changing profiles. List each model’s `reasoningEfforts` in the order received. Offer an automatic choice even if the list is empty or missing. A reported `defaultReasoningEffort` is a hint for display. Omit the field for automatic mode, including on the next chat turn.

```python
models = await client.list_models()
selected = next((m for m in models if m.get("reasoningEfforts")), None)
if selected:
    level = selected["reasoningEfforts"][0]
    await client.chat("Compare the two options.", model=selected["slug"], reasoning_effort=level)
    await client.chat("Summarize in one sentence.", model=selected["slug"])
```

The [agent CLI](../examples/README.md#long-running-agent-cli) lists choices on `connect`. Use `run --sample --model YOUR_MODEL --reasoning-effort LEVEL` with values from that list. Higher levels may take longer and consume more plan allowance. A paused run keeps its original model and level. If access changes, AgentPort stops before executing pending tools. It never silently substitutes another level.

For [Ultra](PROTOCOL.md#ultra), check that the current model lists `ultra` and let the user opt in to the additional usage. The local coordinator can send two tool-free subtasks at a time to the same model at `max`. The following limits allow one hour overall and five minutes per response. Ordinary tool calls and specialist requests share the same call budget.

```python
model = next((m for m in models if "ultra" in m.get("reasoningEfforts", [])), None)
if model:
    answer = await client.run(
        "Compare trains and buses for a 200 km trip in terms of cost and time.",
        model=model["slug"], reasoning_effort="ultra",
        timeout_ms=3600000, model_timeout_ms=300000,
        max_tool_rounds=80, max_tool_calls=160, max_stagnant_rounds=3,
    )
```

Existing calls and checkpoints without a selected level continue to use provider defaults. With an older core, a new SDK rejects explicit effort locally. See the [Python](../sdks/python/README.md#reasoning-effort), [Node](../sdks/typescript/README.md#reasoning-effort) and [.NET](../sdks/dotnet/README.md#reasoning-effort) examples and [protocol errors](PROTOCOL.md#reasoning-effort).

## Add a read-only tool

Use this snippet inside an active, connected Python client. `run` exposes registered tools for that request only. It starts with an empty task context and leaves chat history unchanged. Use strict object schemas with every property in `required`. Express optional values as nullable fields. Schema references and extra properties are rejected. Tool outputs must be JSON values. Keep them small and free of private information.

```python
def get_stock(args):
    return {"quantity": {"pencil": 12, "pen": 4}[args["item"]]}

client.register_tool("get_stock", "Look up sample inventory", {
    "type": "object",
    "properties": {"item": {"type": "string", "enum": ["pencil", "pen"]}},
    "required": ["item"],
    "additionalProperties": False,
}, get_stock)
reply = await client.run("Use get_stock to check the pencil quantity.")
```

See [Node](../sdks/typescript/README.md) and [.NET](../sdks/dotnet/README.md) for the corresponding registrations. A model request is untrusted input. Never give the model a generic shell or arbitrary file access. Check authorization and obtain confirmation inside the handler before a consequential action. Cancellation cannot undo side effects.

## Connect tools and save notes

Follow the [MCP and memory guide](MCP.md) for a runnable example, permission defaults, remote connections, note deletion and failure handling. The full runtime supports both features. They stay inactive until you configure them. A direct tool call needs no ChatGPT session. A model-assisted `run` needs the usual connected plan and can send tool metadata and results to OpenAI.

## Upgrade from 0.8.0

Install the matching 0.8.1 SDK and core. Existing chat, Ultra and tool-free team plans work unchanged. The SDK checks `agentTeamControls` before sending a [plan with grants or limits](TEAMS.md#grant-tools-to-a-member). When the capability is absent, update the core. Never strip permissions or limits to force a retry.

Review approval handlers before granting any tool. Display the exact member, call ID, destination and arguments. Absence of `agent` identifies a coordinator call. Checkpointed plans with 0.8.1 controls require a compatible core for inspection, resolution and resume. Finish those runs before downgrading. Keep a single version per profile.

## Upgrade from 0.7.0

Existing calls, including Ultra, use protocol 1 as before. [Named teams](TEAMS.md) are opt-in. The SDK requires `agentTeams` for those runs. A team checkpoint requires a team-capable core on resume. Keep a single version per profile. Linux uses the same encrypted Secret Service transport and credential attributes through the synchronous store adapter.

## Upgrade from 0.6.0

Existing calls keep their text return type and protocol version. Install all parts of the same signed release. [Token reporting and saved chats](USAGE.md) add two negotiated capabilities. New options are optional. Old checkpoints have no historical usage counters, so reports cover only attempts recorded since upgrade. Explicit snapshots require a connected profile.

## Upgrade from 0.3.1

Install the [signed 0.8.1 SDK](SIGNING.md) to use the [agent APIs](AGENT-RUNS.md). Each archive contains the matching core. Start with an empty download directory to keep the previous version and its proofs separate. A raw protocol client can detect `capabilities.agentRuns` and opt into notifications with `agentEvents: true`.

Existing `run` calls still return text, start a separate task, default to 3 tool rounds and 16 calls, and do not write checkpoints unless requested. `on_text`, current approval policies and `resumeAfterLimit` remain supported. Old callers that check `budget` can additionally inspect `reason`. A long run from the experimental Python patch can keep its three keyword arguments. Discard the patch when building this source. Existing chat and note records need no conversion. A prior uncheckpointed task cannot be recovered.

Add a progress callback and capture `runId` before enabling persistence. Make retention visible to the user. Recreate the same approved configuration before resuming. Assign `toolIdentity` for persistent local handlers. Use `getRun` after interruption and avoid wrapping model or tool calls in a general retry loop. See [SDK method names and wire fields](PROTOCOL.md#agent-runs).

## Testing an upgrade from 0.8.1

[Verify the published 1.0.0-rc.1 packages](RC-TESTING.md#verify-the-published-candidate) (Python `1.0.0rc1`) or [build the SDK and Core together](LOCAL-BUILD.md). Use a disposable profile and separate package caches. Review the [migration checklist](COMPATIBILITY.md) and check [capability flags](CAPABILITIES.md). After cancelling, [check for idle](PROTOCOL.md#check-whether-the-core-is-free) before starting more work. The [catalog examples](../examples/agent-sessions/README.md) include consent checks, bounded image reads, explicit grants, citations and reopening a turn. See [what was exercised during upgrade](CAPABILITIES.md#upgrade-rehearsal) before opening existing data. The [Russian guide](GUIDE.ru.md) covers the same workflow.

## Upgrade from 0.2

The existing SDK imports and protocol version remain valid. Pick a platform-specific npm tarball or replace your `AgentPort` package reference with `AgentPort.<RID>`. Keep the `AgentPort` C# namespace. Each deployment should include exactly one matching runtime. Existing encrypted profiles open with an empty set of notes. Do not mix different core versions on one profile. Older cores can discard notes when rewriting the record.

## Upgrade from 0.1

Replace the TypeScript-only `Connector` and storage adapter with the SDK's `AgentPort` client. The native process now owns browser handoff and persistence. Replace Zod tool definitions with JSON Schema and pass explicit handlers. Create fresh profiles. Never copy old credentials into the SDK. Disconnect any unused registration separately. See the [API map and protocol](PROTOCOL.md).
