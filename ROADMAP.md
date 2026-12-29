# AgentPort roadmap

[Latest release](https://github.com/DelureDev/AgentPort/releases/latest) · [Changelog](CHANGELOG.md) · [Verification](docs/VERIFICATION.md) · [Contributing](CONTRIBUTING.md)

AgentPort helps developers add ChatGPT to local applications with Python, JavaScript or TypeScript, and .NET. Each user connects their own eligible plan. The path to 1.0 prioritizes control over the work an app initiates, reliable recovery and a stable integration contract.

This is the working plan as of December 29, 2026. A release target describes intended scope. Check the [published packages](https://github.com/DelureDev/AgentPort/releases) for availability and the verification report for the limits of testing.

## Through 0.7.0

| Version | Delivered |
| --- | --- |
| 0.1 | Browser sign-in, model discovery, streaming and typed tools in the original TypeScript connector |
| 0.2 | Local Rust core, protocol 1 and three native SDK families |
| 0.3–0.3.1 | MCP, protected profile notes, project signatures, installed examples and public beta |
| 0.4 | Bounded agent runs, progress, pause, cancellation, encrypted checkpoints and explicit recovery |
| 0.5 | Profile-specific model and reasoning selection |
| 0.6 | Ultra specialists, long-running segments, loop detection and release automation |
| 0.7 | Token reports, shared thresholds, context estimates, local compaction and encrypted chat snapshots |

## 0.8.0 · Agent teams

- Define named specialists with independent instructions, models and reasoning levels in all three SDKs.
- Run a pair concurrently, sequence multiple stages, send their findings to a reviewer and let the coordinator synthesize a final answer.
- Validate the plan before generation. Bound fan-out and depth, keep tools with the coordinator, account for each member and reuse completed work on explicit resume.
- Preserve existing chat, ordinary runs, Ultra and protocol 1. Verify signed packages for Windows x64, macOS ARM64 and Linux x64 and ARM64.

See [team examples and limits](docs/TEAMS.md) and the [wire contract](docs/PROTOCOL.md#agent-teams).

## 0.8.1 · Agent permissions and recovery

- Give each member an explicit list of host and MCP tools. Require fresh approval for every action in a team with grants, including coordinator actions. Keep member tool histories private and prevent nested delegation.
- Apply [individual limits](docs/TEAMS.md#budgets-and-repeat-limits) within the shared task budget. Bound stage depth and repeated actions across the whole run.
- Recheck identity, model access and tool configuration on resume. Require [receipt verification](docs/AGENT-RUNS.md#reconcile-a-missing-result) when a reply is lost. Test process termination before dispatch, after a write and after recording its result.

See the [inventory team with explicit grants](examples/team-tools.json), [SDK contract](docs/PROTOCOL.md#agent-teams) and [verification report](docs/VERIFICATION.md).

## 0.9.0 · Installation and reliability

- Verify ownership and trusted publishing for PyPI, npm and NuGet. Resolve the existing PyPI name collision and document migration before publishing. Until then use [verified GitHub packages](docs/PACKAGING.md).
- Add an `agentport doctor` command with safe diagnostics. Improve MCP reconnection, session cleanup and compatibility with real servers.
- Exercise network failures, provider limits and interrupted operations. Assess Authenticode, Developer ID and Apple notarization when signing identities are available.

## 0.9.1 · Adoption and compatibility

- Provide complete English and Russian guides and runnable host applications in Python, TypeScript and C#.
- Test supported upgrade paths with real prior-version fixtures for profiles, notes, tasks and saved conversations. Document downgrade limits.
- Run extended workload and fault tests. Measure memory, recovery time, concurrency and budget behavior. Review dependencies, permissions and storage.

## 1.0.0-rc.1 · Public testing

Freeze the proposed public APIs and protocol compatibility rules. Add a verified prerelease path that leaves the stable download pins in place. Distribute signed candidates, commission an independent security review and collect feedback from several independent applications. Retest fixes and record open issues.

## 1.0.0 · Stable contract

Release when the following conditions are met.

- Public APIs in all three SDKs have documented 1.x compatibility and deprecation guarantees. The core protocol has a versioned compatibility matrix.
- Migration, sustained workloads, crash recovery and the independent review have recorded results. No known critical defects remain.
- Multiple real applications have validated the supported integration paths. The documentation, support policy and upgrade instructions match the shipped behavior.
- Every supported package is built, signed, downloaded and installed in the release checks.

## Beyond 1.0

Persistent reasoning remains deferred pending provider support. Additional providers, mobile SDKs, a standalone graphical client, voice and direct image or file inputs are outside the 1.0 scope. Local checkpoints remain available independently of reasoning mode.
