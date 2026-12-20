# AgentPort examples

[Try a first conversation](first-chat.md) in Python, JavaScript, TypeScript or C# with a verified release package. For a tool exercise without an account, continue below.

## Offline inventory examples

`mcp_inventory.py` is a read-only stdio MCP server with fixed synthetic stock:
12 pencils and 4 pens. It reads protocol messages from stdin and writes replies
to stdout; it does not read inventory files, write notes, or access the network.
The host chooses the executable, configuration and approval policy. Review any
server before executing it: MCP servers are processes with the host's privileges.

The Python, JavaScript, TypeScript and C# consumers all list `inventory.stock`,
check that a call without an approval handler is refused, then install a handler
that approves only the inventory server's `stock` call with exactly
`{"item":"pencil"}`. They assert the result is 12 and close their client.
They never sign in or make a model request. Each uses a fresh example profile;
the automatic verifier also isolates profile directories in temporary storage.

Start at the repository root with the [native build prerequisites](../docs/LOCAL-BUILD.md#prerequisites).
If you already ran the Python walkthrough, move the previous `out/local`
directory aside or use a clean checkout. The builder preserves existing files
and requires an empty output directory. If you already built all three SDKs,
skip the first command.

```powershell
python scripts/build_local.py --sdk all
python sdks/verify_install.py --local out/local
```

Requirements: Python 3.11+, Node 22+, .NET SDK 8 and locally available .NET 8
reference packs. The verifier checks artifact hashes, installs the wheel and
Node tarball offline, restores the local NuGet package, compiles TypeScript,
and runs these exact example sources. Package installation and execution use
external temporary directories. The build/development setup can require network
access; the inventory examples themselves do not.

You can also use a complete [verified release directory](../docs/SIGNING.md).
Point the verifier at the directory containing all twelve SDK packages,
`SHA256SUMS` and the generated notices. Keep the two proof files separate.

```powershell
npm --prefix sdks/typescript ci --ignore-scripts
python sdks/verify_install.py PATH_TO_PACKAGES
```

To run a single consumer after installing its platform artifact, create a trusted
JSON configuration (replace both absolute paths):

```json
{
  "memory": false,
  "mcpServers": {
    "inventory": {
      "command": "/absolute/path/to/python",
      "args": ["-I", "/absolute/path/to/examples/mcp_inventory.py"]
    }
  }
}
```

Pass the absolute configuration filename as the first argument. For Python:

```powershell
python -m pip install --no-index --no-deps PATH_TO_WHEEL
python examples/inventory.py ABSOLUTE_CONFIG_PATH
```

For JavaScript, copy `inventory.mjs` into your consumer project so module
resolution finds its installed package:

```powershell
npm install --ignore-scripts --offline --no-audit --no-fund PATH_TO_TGZ
node inventory.mjs ABSOLUTE_CONFIG_PATH
```

For TypeScript copy `inventory.mts` into that project, then compile it using your
installed TypeScript compiler and run the emitted module:

```powershell
tsc --strict --target ES2022 --module NodeNext --moduleResolution NodeNext --outDir compiled inventory.mts
node compiled/inventory.mjs ABSOLUTE_CONFIG_PATH
```

For C#, create a .NET 8 console project, copy `Inventory.cs` to `Program.cs`, add
the matching `AgentPort.RID` package from your local artifact directory, then run:

```powershell
dotnet add package AgentPort.win-x64 --version 0.3.1 --source ABSOLUTE_PACKAGES_PATH
dotnet run -- ABSOLUTE_CONFIG_PATH
```

Replace RID and version with those of your artifact. The automatic verifier
performs these steps with isolated caches and a NuGet configuration containing
only the local source. Expected output for every consumer includes
`Refused without host approval` and `Approved: pencil stock = 12`.

See the [MCP guide](https://github.com/DelureDev/AgentPort/blob/main/docs/MCP.md)
for configuration, permission and lifecycle details.
