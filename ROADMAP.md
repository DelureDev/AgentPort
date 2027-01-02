# AgentPort roadmap

[Latest release](https://github.com/DelureDev/AgentPort/releases/latest) · [Changelog](CHANGELOG.md) · [Verification](docs/VERIFICATION.md) · [Contributing](CONTRIBUTING.md)

AgentPort helps developers add ChatGPT to local applications with Python, JavaScript or TypeScript, and .NET. Each user connects their own eligible plan. The path to 1.0 prioritizes control over the work an app initiates, reliable recovery and a stable integration contract.

This is the working plan as of January 2, 2027. A release target describes intended scope. Check the [published packages](https://github.com/DelureDev/AgentPort/releases) for availability and the verification report for the limits of testing.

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

## Path to 1.0 · Personal agents

The [approved requirements in Russian](docs/AGENTPORT-1.0-SPEC.ru.md) extend 0.8.1. Vision, Web Search and Agent Sessions are required for 1.0. The sequence below describes development dependencies. The 0.9 milestones organize work incorporated into the first 1.0 candidate. The existing installation, compatibility and release milestones below remain mandatory.

| Stage | Acceptance gate | Depends on |
| --- | --- | --- |
| 0 | Reconcile 0.8.1 with the specification and [record protocol and storage decisions](docs/CAPABILITIES.md) | — |
| 1 | Protocol 1 feature discovery, unknown model metadata, actionable errors and old-core rejection in all SDKs | 0 |
| 2 | One-shot PNG/JPEG inspection with streaming, cancellation, bounded decoding, privacy and image-aware usage | 1 |
| 3 | Opt-in hosted search, verifiable completed calls, Unicode citations, sources and safe errors | 1 |
| 4 | Multi-turn agents use existing execution, tool permissions and budgets with isolated histories | 1 |
| 5 | Atomic owner-bound snapshots, explicit recovery, turn deduplication and whole-turn context limits | 4 |
| 6 | Exercise an observation, local tools, cited research, comparison and restart together in a synthetic application | 2–5 |
| 7 | Complete both 0.9 milestones below, SDK and upgrade matrices, stress and fault measurements, guides and examples | 6 |
| 8 | Independent review, signed RC and installed-package checks on every target under the existing release procedure | 7 |
| 9 | Meet *all* stable gates below, document verification limits and obtain the release decisions | 8 |

Each stage needs regression tests, an independent review of substantive changes, fixes and fresh verification. Keep account checks voluntary and separate. No stage authorizes distribution or publication. See [release controls](docs/RELEASE.md).

### Development status · January 2, 2027

| Stage | State | Evidence or remaining work |
| --- | --- | --- |
| 0–6 | Implemented | [Protocol 1](docs/PROTOCOL.md), isolated image inspection and search, owner-bound sessions, journal recovery and synthetic combined scenarios across the three SDK families. |
| 7 | Local engineering complete | [Verification results](docs/VERIFICATION.md#development-toward-10) cover diagnostics, real MCP test servers, interruption, cancellation, sustained workloads, resource samples, [upgrade checks](docs/COMPATIBILITY.md), [English](docs/GUIDE.md) and [Russian](docs/GUIDE.ru.md) guides and [host examples](examples/agent-sessions/README.md). See the external distribution prerequisites below. |
| 8 | RC published, independent assessment open | [1.0.0-rc.1](https://github.com/DelureDev/AgentPort/releases/tag/v1.0.0-rc.1) shipped as a prerelease after [PR #28](https://github.com/DelureDev/AgentPort/pull/28). [All twelve SDK packages](docs/VERIFICATION.md#published-release-candidate) passed installation on their target platforms. Use the [proposed contract](docs/COMPATIBILITY.md#candidate-api-freeze) and [desktop threat model](docs/AgentPort-threat-model.md) for review. |
| 9 | Pending | Review independent security findings and [application reports](docs/RC-TESTING.md#report-a-result). Resolve and retest defects, confirm the stable contract and repeat all release gates for the stable packages. |

The public stable download pins stay on 0.8.1. The [registry plan](docs/PACKAGING.md) keeps the GitHub distribution name `agentport` for existing downloads and proposes `deluredev-agentport` for PyPI. The import and CLI stay `agentport`. Ownership and trusted publisher evidence remain open for all three registries. Windows Authenticode, Apple Developer ID and notarization require separate identities. No source check grants distribution rights or implies that those credentials exist.

## 0.9.0 · Installation and reliability

- Verify ownership and trusted publishing for PyPI, npm and NuGet. Resolve the existing PyPI name collision and document migration before publishing. Until then use [verified GitHub packages](docs/PACKAGING.md).
- Add an `agentport doctor` command with safe diagnostics. Improve MCP reconnection, session cleanup and compatibility with real servers.
- Exercise network failures, provider limits and interrupted operations. Assess Authenticode, Developer ID and Apple notarization when signing identities are available.

## 0.9.1 · Adoption and compatibility

- Provide complete English and Russian guides and runnable host applications in Python, TypeScript and C#.
- Test supported upgrade paths with real prior-version fixtures for profiles, notes, tasks and saved conversations. Document downgrade limits.
- Run extended workload and fault tests. Measure memory, recovery time, concurrency and budget behavior. Review dependencies, permissions and storage.

## 1.0.0-rc.1 · Public testing

The [public candidate](docs/RC-TESTING.md#verify-the-published-candidate) is available for testing the proposed 1.x API and protocol guarantees. The [four-platform checks](https://github.com/DelureDev/AgentPort/actions/runs/53225713831) cover the signed packages. The stable download helper remains on 0.8.1.

Commission an independent security review and collect feedback from several independent applications. Record open issues, fix confirmed defects and repeat the affected checks before considering 1.0 stable.

## 1.0.0 · Stable contract

Release when the following conditions are met.

- Public APIs in all three SDKs have documented 1.x compatibility and deprecation guarantees. The core protocol has a versioned compatibility matrix.
- Migration, sustained workloads, crash recovery and the independent review have recorded results. No known critical defects remain.
- Multiple real applications have validated the supported integration paths. The documentation, support policy and upgrade instructions match the shipped behavior.
- Every supported package is built, signed, downloaded and installed in the release checks.

## Beyond 1.0

Persistent reasoning remains deferred pending provider support. Additional providers, mobile SDKs, a standalone graphical client, voice, arbitrary document uploads and automatic screen capture are outside the 1.0 scope. Local checkpoints remain available independently of reasoning mode.
