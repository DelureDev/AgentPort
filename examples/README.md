# AgentPort examples

## Long-running agent CLI

Install the AgentPort 0.8.1 Python wheel for your platform. This demo
uses your own eligible, separately authenticated ChatGPT session. It never signs
in automatically. Running or resuming sends task context to the provider and
consumes plan allowance or credits if enabled. MCP servers run with your host
privileges: review a configuration before passing it to this program.

Start from the repository root in an interactive terminal. The optional
`connect` command opens browser authorization only after a typed confirmation.
It lists model slugs, available reasoning levels and any reported default for this profile. Add `--reasoning-effort LEVEL` to `run` with an exact value listed for your model. Omit the option for automatic effort. Resume keeps the original selection.

```powershell
python examples/agent_run.py --profile agent-demo connect
python examples/agent_run.py --profile agent-demo run --sample --model YOUR_MODEL
```

To run three specialists before the coordinator, add `--team examples/team.json` to the sample run. This sends the task to an analyst and critic in parallel, then sends their findings to a reviewer. Each member uses a separate generation request. Only the coordinator can use the inventory tool. Review the [plan](team.json) and [team guide](../docs/TEAMS.md) first. Use the same profile and omit `--team` when resuming.

The optional [tool-enabled plan](team-tools.json) gives two named readers one
synthetic inventory lookup each, followed by a reviewer and coordinator. Review
its instructions, grants and budgets first, then explicitly authorize **every**
grant on the command line:

```powershell
python examples/agent_run.py --profile agent-demo run --sample --model YOUR_MODEL --team examples/team-tools.json --grant pencil_reader=inventory.stock --grant pen_reader=inventory.stock
```

Missing, extra and duplicate grants stop before client creation or server
configuration. A grant permits that member to request the exact tool; the host
still asks before each individual call. It never creates an `allow` rule. The
original `team.json` needs no grants and continues to work. A custom trusted plan
may grant an exact MCP name or `local.name`; this sample config provides only
`inventory.stock`.

`team.maxDepth` accepts 1 through 8 and caps the number of ordered stages; members
cannot create recursive agents. `team.maxRepeatedCalls` accepts 0 through 512
additional identical actions across the whole run. Its default is 0 for a
tool-enabled team. The sample permits one additional identical action so the
coordinator can verify the lower-stock observation. Each member's optional
`budget` has positive integer fields `maxModelCalls`, `maxToolCalls`,
`maxToolRounds`, `maxTokens`, `maxContextBytes` and `maxToolResultBytes`, applied
per run/resume segment. Model attempts and actual tool calls each consume one
shared call, as well as their applicable member budgets. Increase `--calls` for
a larger reviewed plan. These local limits do not guarantee a provider charge
ceiling.

Add `--max-tokens 50000 --context-window-tokens 32000 --auto-compact` to `run` or `resume` to try the [token controls](../docs/USAGE.md). The demo displays reported input and output, cached input, estimated context fill and warning codes. A generation already in progress may cross the local threshold. Use `--no-auto-compact` to turn compaction off on resume.

The bundled server checks fixed synthetic pencil and pen stock. The default task
compares both quantities and verifies the lower-stock item. It performs no real
database operations. To use an independently reviewed MCP server, replace
`--sample` with `--config ABSOLUTE_CONFIG.json` and supply `--prompt "Your task"`.
Use `ask` permissions for actions requiring approval; the demo refuses configs
with `allow` tools. Sample approvals accept only the two exact inventory lookups.

Progress lines show actual sequenced events, run IDs, rounds, actors, tool call IDs,
statuses and budgets. At an approval prompt inspect the displayed exact request,
then type `approve NUMBER` or `deny NUMBER`. Approval applies once to that pending
call; the request shows the immutable member actor (or `coordinator`) and call ID
when supplied by the core. Stale numbers do nothing, and EOF denies outstanding/future approvals.
Progress does not show hidden reasoning. Tool arguments are displayed only for
the explicit approval decision. A final result is printed as `finalAnswer`.

While a task is active, type `pause` for a cooperative checkpoint or `cancel` to
cancel it. Wait for the terminal status/error before closing the process. A pause
can wait for an in-flight operation; it does not promise to undo that operation.
The demo opts into persistent checkpoints, which can contain sensitive task data.
Reuse the same app/profile and trusted MCP configuration after restarting:

```powershell
python examples/agent_run.py --profile agent-demo list
python examples/agent_run.py --profile agent-demo get RUN_ID
python examples/agent_run.py --profile agent-demo resume RUN_ID --sample
python examples/agent_run.py --profile agent-demo cancel RUN_ID
python examples/agent_run.py --profile agent-demo delete RUN_ID
python examples/agent_run.py --profile agent-demo sign-out
```

Resume accepts neither `--team` nor `--grant`: stored member grants are immutable.
Before configuring servers or sending another model request, it displays those
grants and a recovery summary without printing member instructions, private
outputs or tool results. Review the stored grants before approving a resumed
call. Use the explicit `get` command when you need the full checkpoint and call
journal for recovery; its output can contain sensitive task data.

Do not open two active clients with the same profile. Use the live terminal
commands during a run; separate-process controls apply after that client exits.
`--rounds` (default 20), `--calls` (64), and `--timeout-ms` (600000) control each
run/resume budget. In 0.8.1 the ceilings are 512 rounds, 512 calls and 24 hours.
Use `--model-timeout-ms` for each model response. `--max-stagnant-rounds`
defaults to 3 and accepts 0 to disable the repeated-action check. With
`--reasoning-effort ultra` on a supported model, each specialist uses a call
and additional plan allowance. Resume retains the original model and context. `get` reports
the core's reason, resumability, recovery guidance and call journal. Unknown or
still-sent outcomes and `verify_operation` recovery are refused automatically.
Verify the external operation independently; a host integration may then attest
its receipt through `resolve_run`. This CLI deliberately has no receipt-forging
or automatic retry command. Review non-resumable failures before starting anew.
Deleting a checkpoint does not undo external changes.

The new CLI has a fully synthetic offline test suite (no login, network, model
requests or external tool processes):

```powershell
python -m unittest discover -s examples/tests -p test_agent_run.py -v
```

**Try a real local tool without signing in.** [Set up the Python example](../docs/QUICKSTART.md) or [download the 31-second screen recording (MP4)](https://github.com/DelureDev/AgentPort/raw/refs/heads/main/docs/assets/try-offline.mp4). If you already installed the wheel, run `python examples/try_offline.py` with that environment's Python from the repository root.

[Try a first conversation](first-chat.md) in Python, JavaScript, TypeScript or C# for real ChatGPT suggestions with separate sign-in and sending decisions. [Build your own app](../docs/BUILD-WITH-AI.md) when you're ready.

## Recording transcript

The recording shows [this Python program](try_offline.py) in a terminal on Windows x64 with the published 0.3.1 SDK. Captions describe the steps. Input is scripted and the tool's responses come from the running local sample server. It uses synthetic data. There is no browser sign-in, model call or account access.

| Action | What appears |
| --- | --- |
| Start the example | `Signed out. No ChatGPT requests.` |
| Enter `pencil` | `Allow inventory.stock to check pencil once? [y/N]` |
| Decline with `n` | `Declined. The tool did not run.` |
| Enter `pencil` again and approve with `y` | `In stock: 12 pencils.` |
| Press Enter at the item prompt | `Inventory disconnected. Still signed out.` |

The example starts only the included [local inventory server](mcp_inventory.py). It asks before each lookup. You can also try `pen`. Redirecting input or output stops the interactive demo before starting the server. For a scripted check, follow the steps below.

## Automated check

Use [a supported computer](../docs/QUICKSTART.md#check-your-computer-first) with Node.js 22+ and Python 3.11+. Open the [extracted project folder](../docs/QUICKSTART.md#get-python-and-the-example). Use `python3` or `py -3.13` for `python` if needed.

```sh
node scripts/get_sdk.mjs python
python scripts/check_live.py --offline
```

The first command downloads and verifies the SDK. The second runs the checks locally. Expect the final line to confirm approval, stock of 12 and disconnect.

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
dotnet add package AgentPort.win-x64 --version 0.8.1 --source ABSOLUTE_PACKAGES_PATH
dotnet run -- ABSOLUTE_CONFIG_PATH
```

Replace RID and version with those of your artifact. The automatic verifier
performs these steps with isolated caches and a NuGet configuration containing
only the local source. Expected output for every consumer includes
`Refused without host approval` and `Approved: pencil stock = 12`.

See the [MCP guide](https://github.com/DelureDev/AgentPort/blob/main/docs/MCP.md)
for configuration, permission and lifecycle details.

[Vision, hosted search and persistent sessions: offline-first Python, JavaScript and C# examples](agent-sessions/README.md).
