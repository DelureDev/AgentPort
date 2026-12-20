# Integrate AgentPort

[Overview](../README.md) · [FAQ](FAQ.md) · [Host checklist](INTEGRATION.md) · [Security](../SECURITY.md)

## Install the SDK

**New here?** Follow one [complete example](../examples/first-chat.md) for Python, JavaScript, TypeScript or C#. It includes setup, consent, a streamed answer and sign-out. For an existing app, use the commands below.

The [GitHub prerelease](https://github.com/DelureDev/AgentPort/releases/tag/v0.3.1) includes the native runtime. The project has no PyPI, npm or NuGet registry release. Avoid CI artifacts and third-party mirrors.

- **Prebuilt packages.** From a trusted checkout of current `main` with Node 22+, run `node scripts/get_sdk.mjs python`, `node scripts/get_sdk.mjs node` or `node scripts/get_sdk.mjs dotnet`. The helper verifies the signature, approved manifest and source commit, checks the package and checksum file, then saves them in `out/packages` and the proofs in `out/proofs`. It never installs or runs a download. You can also [verify files manually](SIGNING.md).
- **From source.** [Build for this computer](LOCAL-BUILD.md) and replace `out/packages` with `out/local` below.

The commands assume you are in your app or virtual environment. Adjust the archive paths to your checkout. The chat snippets require informed consent, open the system browser when needed and can consume plan allowance and extra credits. [Try an offline example first](../examples/README.md).

| System and runtime architecture | RID | Python wheel suffix | Protected storage |
| --- | --- | --- | --- |
| Windows x64 | `win-x64` | `win_amd64` | Credential Manager |
| macOS 11+ ARM64 | `osx-arm64` | `macosx_11_0_arm64` | Keychain |
| Linux glibc 2.35+ x64 | `linux-x64` | `manylinux_2_35_x86_64` | Secret Service |
| Linux glibc 2.35+ ARM64 | `linux-arm64` | `manylinux_2_35_aarch64` | Secret Service |

Use a native runtime on a supported desktop with a system browser. macOS Intel, Windows ARM64, 32-bit processes, Alpine/musl, mobile, browsers and serverless platforms are outside this release. The OS version must also support the chosen language runtime. Linux persistence requires an unlocked Secret Service session. Platform policy may require signed software. These builds do not carry a publisher code signature or Apple notarization. Follow your OS policy.

Each SDK archive includes only its target binary. Replace `win-x64` in the npm and NuGet examples with your deployment RID. Python picks the compatible wheel from the directory.

### Python

```sh
python -m pip install --no-index --find-links ./out/packages agentport==0.3.1
```

[Run a Python example](../examples/first-chat.md#python) or [review the SDK](../sdks/python/README.md). A regular virtual environment with Python 3.10+ is enough. Windows users with the Python launcher can substitute `py -3.13` for `python`. Cancellation uses `asyncio.Task.cancel()`. Register a callback with `client.on_text(handler)`.

### JavaScript and TypeScript

```sh
npm install --ignore-scripts --offline --no-audit --no-fund ./out/packages/agentport-connector-0.3.1-win-x64.tgz
```

Use a Node 22+ ES module. TypeScript users get declarations from the same archive. In Electron, keep the SDK in a trusted main process and ship the executable outside ASAR. Do not expose a generic IPC bridge to web content.

Run the [JavaScript](../examples/first-chat.md#javascript) or [TypeScript](../examples/first-chat.md#typescript) example. The [Node SDK](../sdks/typescript/README.md) includes type declarations. For compilation use NodeNext modules, Node type declarations and an ES2022 target.

### C# and .NET

From a .NET 8+ project, adjust the source path to point to the directory containing the NuGet archive.

```sh
dotnet add package AgentPort.win-x64 --version 0.3.1 --source ./out/packages
```

[Run the C# example](../examples/first-chat.md#c) or [review the SDK](../sdks/dotnet/README.md). It asks separately for sign-in and model use. Subscribe to `client.OnText` to receive text as it arrives.

The NuGet package supplies RID-specific native assets. Use normal directory deployment with the executable and library on disk. Single-file and Native AOT publishing are unverified. Keep native assets executable and restrict write access to trusted installers.

## Manage a connection

1. Use your actual app name and a stable, opaque local profile ID. The default profile is `default`. A profile holds one registration and one verified identity. Use separate profiles for separate accounts. Run one client at a time for a profile.
2. Start with the session query. Show the account and any warning. Ask the user before invoking browser sign-in. A successful browser redirect only indicates that the callback arrived. Check the returned state in the app.
3. Enable model use only for `connected`. Offer sign-in for `signed-out` or `reauth-required`. For `signed-in-no-plan`, explain the missing permission and offer a user-initiated consent retry.
4. List models for the connected account. Use a returned `slug` or omit `model` to select the first visible model. Do not assume a particular model or workspace is available.
5. Serialize operations. Cancellation and sign-out can interrupt an active turn. Wait for in-flight work to settle. Refrain from automatic retries, especially after tool execution. Handle the [safe error codes](FAQ.md#troubleshooting).
6. Call `clear` to forget conversation history. Closing releases the profile lock while preserving any protected registration. Invoke `sign_out`, `signOut` or `SignOutAsync` to retire the local grant and request revocation. Check warnings and offer [manual disconnection](../SECURITY.md#disconnect-and-recover).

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

## Upgrade from 0.2

The existing SDK imports and protocol version remain valid. Pick a platform-specific npm tarball or replace your `AgentPort` package reference with `AgentPort.<RID>`. Keep the `AgentPort` C# namespace. Each deployment should include exactly one matching runtime. Existing encrypted profiles open with an empty set of notes. Do not mix different core versions on one profile. Older cores can discard notes when rewriting the record.

## Upgrade from 0.1

Replace the TypeScript-only `Connector` and storage adapter with the SDK's `AgentPort` client. The native process now owns browser handoff and persistence. Replace Zod tool definitions with JSON Schema and pass explicit handlers. Create fresh profiles. Never copy old credentials into the SDK. Disconnect any unused registration separately. See the [API map and protocol](PROTOCOL.md).
