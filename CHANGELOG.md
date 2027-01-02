# Changelog

## Unreleased · Verification tools

- Keep temporary .NET tools out of the user's Windows `PATH` and disable development certificate generation during installation and compatibility tests. Compile the test projects without a shared compiler so Windows can remove the temporary files. For the original 1.0.0-rc.1 verification scripts, use the [tagged checkout instructions](docs/RC-TESTING.md#verify-the-published-candidate).

## [1.0.0-rc.1](https://github.com/DelureDev/AgentPort/releases/tag/v1.0.0-rc.1) · January 2, 2027 · Protocol 1 extensions

[Verify and try the prerelease](docs/RC-TESTING.md#verify-the-published-candidate) · [Results on all four platforms](docs/VERIFICATION.md#published-release-candidate) · Stable downloads remain on 0.8.1.

- Add [bounded PNG and JPEG inspection](docs/VISION.md), optional [hosted web search](docs/WEB-SEARCH.md), [owner-bound sessions](docs/AGENT-SESSIONS.md) and SDK capability checks in Python, Node and .NET.
- Keep an atomic, explicitly resumable journal per session. Scope host tools to the approved names and carry only selected text observations between operations.
- Add an offline Python `agentport doctor` command, installed consumer checks and [optional account checks](docs/LIVE-CHECKS.md). The [candidate procedure](docs/RELEASE.md#choose-the-release-channel) preserves signed stable download pins on 0.8.1.
- Require explicit discovery before requesting consent again on a disconnected MCP transport. Add a [storage upgrade test](docs/CAPABILITIES.md#upgrade-rehearsal), freeze the native executable during local packaging and exercise [offline catalog examples](examples/agent-sessions/README.md).
- Ignore late tool calls, text and approval requests after a terminal reply. Drop queued callbacks on local cancellation and deliver standalone search events to Node hosts.
- Add [Core activity snapshots](docs/PROTOCOL.md#check-whether-the-core-is-free) to all SDKs so a host can check when a cancelled operation has settled.
- Bound cleanup of retired HTTP sessions and disable automatic transport retries for provider requests. Add [upgrade checks](docs/COMPATIBILITY.md), local MCP interoperation and resource tests.
- Use Python version `1.0.0rc1` for candidate wheels. The [registry rehearsal](docs/PACKAGING.md) keeps the GitHub distribution and Python import unchanged.

## 0.8.1 · Agent permissions and recovery

- Grant each [team member](docs/TEAMS.md) specific host or MCP tools. Calls from teams with grants require per-action approval for members and coordinator. The [CLI](examples/README.md#long-running-agent-cli) checks each grant before connecting to servers.
- Limit member model requests, tool calls, rounds, tokens, context and result bytes inside the shared budget. Set `maxDepth` and a run-wide `maxRepeatedCalls` limit.
- Keep receipts in the requesting member’s history. Recheck access and identity on resume, request consent again for unsent actions and require reconciliation of uncertain effects. Preserve completed 0.8.0 team work.
- Support these controls in Python, Node.js, TypeScript and .NET through protocol 1 and `agentTeamControls`. Older cores can still run original team plans. [Upgrade guide](docs/GUIDE.md#upgrade-from-080)

## 0.8.0 · Agent teams

- Define a [team](docs/TEAMS.md) on a Python, JavaScript, TypeScript or C# run. Assign instructions, models and reasoning levels to named specialists. Run pairs in parallel and add a separate review stage before synthesis.
- Inspect member results, track per-model and per-member usage and resume eligible tasks without rerunning successful members. Calls and token thresholds are shared. Only the coordinator has tools.
- Keep protocol 1 and existing text responses. Added the `agentTeams` capability, [CLI plan](examples/team.json) and [roadmap](ROADMAP.md).
- Use the synchronous encrypted Secret Service store directly on Linux. Preserve existing credential identifiers and remove the unused async dependency chain from the lockfile.

## 0.7.0 · Usage, context and saved chats

- Read reported input, output and cached input by task, model and Ultra specialist. Unreported attempts stay visible, including interruptions recovered from disk.
- Set an optional segment token threshold, inspect estimated context fill, receive warnings and enable local compaction. A running response can exceed the threshold. No extra model call is made for compaction.
- Save, list, restore and delete named conversations in encrypted profile storage. Ordinary chat remains in memory by default.
- All three SDKs retain protocol 1 and existing text returns. See [the usage guide](docs/USAGE.md), [upgrade instructions](docs/GUIDE.md#upgrade-from-060) and [agent demo](examples/README.md#long-running-agent-cli).
- The release workflow checks all four platforms and separates optional account tests from signing and publication.

## 0.6.0 · Ultra and longer agent runs

- Choose [Ultra](docs/PROTOCOL.md#ultra) for a supported model in Python, Node.js or .NET. AgentPort coordinates up to two concurrent specialists. They use the same model at `max` and have no tools. Each uses one call and additional plan allowance.
- Set [segment budgets](docs/AGENT-RUNS.md#longer-tasks) up to 24 hours, 512 tool rounds and 512 calls. The defaults remain 120 seconds, 3 rounds and 16 calls. A separate timeout can bound each model request.
- Pause before repeating a batch after three identical rounds and results. Review the pending actions and explicitly resume, adjust the threshold or disable the guard for intentional polling.
- Protocol 1 adds `ultra` and `longRuns` capabilities. Persistent reasoning is deferred. The catalog omits it and explicit requests fail locally. Existing opt-in checkpoints remain available.

## 0.5.0 · Reasoning effort

- Discover available levels and the reported default for each model in the current profile. Choose a level for a single chat turn or an entire agent run in Python, Node.js or .NET.
- Keep the chosen model and level across tool calls, the final answer and checkpoint recovery. Inspect the selection in progress events and run details. Resume checks access before executing pending tools.
- Protocol 1 remains compatible. Omitting effort keeps the previous provider request format. See the [wire contract](docs/PROTOCOL.md#reasoning-effort) and [agent CLI](examples/README.md#long-running-agent-cli).

## 0.4.0 · Agent runs

- Added bounded per-run budgets, a final answer round and negotiated progress events across Python, TypeScript and .NET. Existing defaults and protocol 1 remain supported.
- Added pause, cancel, listing, inspection, explicit resume, host-attested resolution and deletion. Opt-in encrypted checkpoints protect pending batches and completed receipts across process exit.
- Blocked continuation of unknown calls until reconciled. Added operation-key bindings, reviewed parallel reads and opt-in duplicate result compaction.
- Added [migration guidance](docs/GUIDE.md#upgrade-from-031), a [CLI demo](examples/README.md#long-running-agent-cli) and offline fault tests. Includes platform packages for Python, Node.js and .NET.

## Building with an AI assistant

- Start in an empty folder or [add a feature to an existing app](docs/BUILD-WITH-AI.md). Both prompts link to the SDK and security guidance.
- Follow the [beginner quickstart](docs/QUICKSTART.md) on Windows, macOS or Linux. [Watch the recording](examples/README.md#recording-transcript) or run a local tool, decline and approve a lookup, then disconnect without signing in.
- Find [answers about account access, files, costs and removal](docs/FAQ.md). These additions are in the current repository. The signed 0.3.1 release packages are unchanged.

## Getting started with 0.3.1

- Download [signed packages](https://github.com/DelureDev/AgentPort/releases/tag/v0.3.1) and try the [first conversation](examples/first-chat.md) in four languages without compiling Rust.
- Added a verified download helper, pinned Python wheel hashes, an illustrated walkthrough and [prompts for coding assistants](docs/BUILD-WITH-AI.md) on the main branch after the source tag. The original SDK packages are unchanged.

## 0.3.1 · Public Beta

- Added explicit sign-in and usage prompts to all SDK quickstarts. Packaging checks that the exact reviewed examples are present in each archive.
- Added a required native check that runs the full matrix for changes to native inputs. Only manual runs on `main` can upload binaries. Public uploads also require explicit opt-in.
- Added a [host-only build](docs/LOCAL-BUILD.md) and actionable recovery when the account check cannot find a verified wheel.
- Added [offline inventory consumers](examples/README.md) in Python, JavaScript, TypeScript and C#. CI runs the installed examples and an offline [npm staging rehearsal](docs/PACKAGING.md) on all four targets.
- Added [project signatures](docs/SIGNING.md) for SDK archives and native core digests. No OS publisher signature or registry publication.
- Reworked the [integration guide](docs/GUIDE.md), [FAQ](docs/FAQ.md) and [documentation index](docs/README.md). The SDK wire protocol remains at version 1.

## 0.3.0

- Added an opt-in MCP tools client for local stdio and Streamable HTTP endpoints, atomic discovery, per-tool policies and per-call approval callbacks across all SDKs. ChatGPT remains the sole model provider.
- Added encrypted profile notes with explicit selection per turn, deletion and sign-out cleanup.
- Added a [read-only inventory example](examples/mcp_inventory.py) and an offline end-to-end check.
- Split npm and NuGet artifacts by target. Use [the migration guide](docs/GUIDE.md#upgrade-from-02) to choose the right package. Python continues to use platform wheels.
- Added a base build without MCP and memory, a CI size report, and installed MCP checks for all four targets.

## 0.2.0

AgentPort now ships a local Rust runtime with SDKs for Python, JavaScript/TypeScript and C#.

- Added native packages for Windows x64, macOS ARM64 and glibc Linux x64/ARM64. Installation needs no separate runtime download.
- Moved browser OAuth, identity verification, token rotation, session storage and model requests into a child process. Added a versioned [JSON-RPC protocol](docs/PROTOCOL.md).
- Added per-profile locking, encrypted local sessions with OS-protected keys and explicit warnings for memory-only use and uncertain revocation.
- Added ordered streaming, cancellation, model discovery, in-memory chat, separate tool runs, strict JSON Schema checks and limits on calls and output.
- Added native vault tests, isolated package installation checks, platform and binary verification, and dependency notices covering all four targets.

**Migration is required.** The 0.1 TypeScript API, Electron adapter and saved sessions are not interchangeable with 0.2. Use a fresh registration. See the [upgrade guide](docs/GUIDE.md#upgrade-from-01).

## 0.1.0

The first [TypeScript-only release](https://github.com/DelureDev/AgentPort/tree/v0.1.0) provided browser sign-in, model discovery, streaming chat and typed tools for local Node applications. Its original implementation is retained in the [regression fixture](reference/).
