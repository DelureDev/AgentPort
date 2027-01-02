# AgentPort verification

## Development toward 1.0

January 2, 2027 · [Scope](../ROADMAP.md#path-to-10--personal-agents) · [Compatibility](COMPATIBILITY.md) · [Application test plan](RC-TESTING.md) · [Owner checks](LIVE-CHECKS.md)

### Published release candidate

[AgentPort 1.0.0-rc.1](https://github.com/DelureDev/AgentPort/releases/tag/v1.0.0-rc.1) is an immutable prerelease for application testing. Python uses `1.0.0rc1`. The stable helper still downloads 0.8.1. [Reproduce the candidate checks](RC-TESTING.md#verify-the-published-candidate) from the annotated tag.

| Check | Result | Evidence and limits |
| --- | --- | --- |
| Source and compatibility | Passed | [PR #28](https://github.com/DelureDev/AgentPort/pull/28) passed [SDK and reference checks](https://github.com/DelureDev/AgentPort/actions/runs/53218813055), the [0.8.1 walkthrough](https://github.com/DelureDev/AgentPort/actions/runs/53218812934) and [native tests](https://github.com/DelureDev/AgentPort/actions/runs/53218812979) on the final head. The four targets covered vault reopen, signed 0.8.1 compatibility, storage upgrades and 100 delayed approvals per SDK. [Verify](https://github.com/DelureDev/AgentPort/actions/runs/53220507335) and [Native](https://github.com/DelureDev/AgentPort/actions/runs/53220507317) passed on the merged source. |
| Build and installation | Passed | [Release](https://github.com/DelureDev/AgentPort/actions/runs/53221415737/attempts/2) completed all 16 jobs on [`f6fe7a5`](https://github.com/DelureDev/AgentPort/commit/f6fe7a52c7002d1a903e673b3a54ce2bbab6a685). The first attempt timed out waiting for a macOS runner. The same run resumed with that job. Four runners installed the approved package bytes before signing. |
| Signed manifest | Passed | [The reviewed commit](https://github.com/DelureDev/AgentPort/commit/e0e4a828ea35da170478545d84aa6a17d6cdc33f) adds only the [candidate descriptor](https://github.com/DelureDev/AgentPort/blob/v1.0.0-rc.1/release/agentport-candidate.json). [Verify](https://github.com/DelureDev/AgentPort/actions/runs/53225018585) passed. Node.js and OpenSSL verified the project signature. The SHA-256 of `agentport-release.json` is `f06baeaece1f2c61e9e02ac1bd7db1a208d108cbbfce6fff4d1af0474335fb80`. |
| Public installation | Passed | The [tagged workflow](https://github.com/DelureDev/AgentPort/actions/runs/53225713831) downloaded and verified all 16 assets anonymously on each target. All four wheels, four npm archives and four NuGet packages passed on their own platforms. Each job checked matching Core hashes, installed examples, consent, disconnection and the offline walkthrough. |
| Local reproduction | Passed | A fresh Windows checkout repeated the public and saved-file checks and ran the catalog examples. Repackaging from the original runtimes produced identical wheels and npm member contents. The Windows repack stored the Core as `0644` in each npm archive. The originals use `0755`. NuGet packaging metadata and assembly bytes differed, with matching native files and managed method bodies. The signed manifest covers the original packages. |

The checks used disposable profiles and synthetic inputs. Live account and model behavior, independent security assessment and third-party application reports remain open. The [project signature](SIGNING.md) is separate from platform signing and notarization.

**Windows verifier issue.** The original installation and compatibility checks could leave entries for deleted .NET tool directories in the user's `PATH`. The development scripts now disable this first-use behavior. Repeating both checks with the published Windows packages left the user `PATH` unchanged. For the immutable RC1 tag, use the [terminal settings](RC-TESTING.md#verify-the-published-candidate) before running `--public`.

### Development checks

The local results below cover the source revisions indicated. The unsigned builds used `1.0.0-rc.1` (Python `1.0.0rc1`). Core tests and workloads used `bc1366c`. Fresh SDK builds and installation checks used the tree in `57a923a` with the same Core and the callback fixes. The additional cancellation checks in `0a1aa02` used those installed packages. Windows x64 used GNU, Linux x64 used Debian. Historical results below apply only to their own revisions.

| Check | Result | Evidence and limits |
| --- | --- | --- |
| Release-mode Core | Passed | On both hosts, 128 base, 142 MCP-only, 129 memory-only and 143 full unit tests, with 4, 9, 4 and 9 protocol tests respectively. Stdio tests with MCP. Native vault reopen ran separately on each host. Rustfmt and Clippy on Windows with warnings denied in all four configurations. |
| Provider and failure fixtures | Passed | The real executor handled image inspection, a selected text observation, local tools, hosted search fixtures, comparison and reopen. Tests include exits after dispatch or terminal commit, missing receipts, identity or permission changes, corruption, duplicate submissions and provider failures without automatic replay. |
| SDKs and tools | Passed | On both hosts, 40 Python tests, 25 Node tests, strict TypeScript compilation, the .NET 8 harness, 18 CLI tests and 10 signature helper tests. All 120 tooling tests passed on Linux. Windows passed 119 and skipped one symlink case for lack of privilege. The isolated reference suite passed 73 tests on both hosts, plus Windows Electron and synthetic flow checks. |
| Cancellation and callbacks | Passed | Regression tests cover queued handlers, permission decisions waiting for the writer, terminal replies and readiness during an approval. A cancellation race reproduced in .NET on Linux. After the fixes the harness passed eight consecutive times on each host. In 100 cycles per SDK per host a late approval overlapped a fresh refusal. Only the next separately approved operation reached the MCP server. Cancellation cannot undo an effect that already started. |
| Installed SDKs | Passed | Each local wheel, npm archive and NuGet package contained the same Core for its host. Installed Python, JavaScript, TypeScript and C# examples, 21 example tests, signed-out diagnostics, redirected live refusal, the offline owner walkthrough and the separately staged PyPI identity passed. |
| MCP interoperability | Passed | Filesystem 3.0.0 over stdio and Memory 2.2.5 over stdio and local Streamable HTTP. Each test refused a request, approved two reads with rediscovery and used disposable data. Separate disconnect tests required new consent without replay. |
| Upgrade and downgrade | Passed | Signed 0.8.1 fixtures ran in both SDK/Core directions, including a previously compiled C# consumer. Encrypted [storage rehearsal](COMPATIBILITY.md#reproduce-the-offline-matrix) with a synthetic vault went from 0.8.1 to candidate, back to 0.8.1 and through candidate reopen on both hosts. |
| Dependencies and package contents | Passed | Cargo audit examined 328 locked dependencies. npm audits, Actionlint and 255 generated dependency notices with zero missing items passed. Review [the license supplements](THIRD_PARTY_NOTICES.md) before distribution. |
| Linux ARM64 emulation | Passed | The `6c59013` packages ran under QEMU including installed examples, MCP, signed-out diagnostics, compatibility and Python staging. The four-phase storage test also passed with `bc1366c`, and the `0a1aa02` cancellation checks passed 100 cycles per SDK. The native ARM64 gate is separate. |
| Live model and account checks | Not run | No subscription inference, remote search or OAuth sign-in. Account eligibility, actual image support and provider-specific citation offsets need independent live confirmation. |
| External security assessment and application pilots | Not run | The [internal threat model](AgentPort-threat-model.md), independent code reviews and synthetic hosts are available for the reviewers. Real application reports remain open. |
| Registry and platform signing | Blocked | [Registry ownership and trusted publishing](PACKAGING.md) need external evidence. Authenticode, Developer ID and notarization require separate signing identities. |

### Hosted PR executable sizes

The [earlier PR measurements](https://github.com/DelureDev/AgentPort/actions/runs/53216409813) at `6c59013` and the [Release jobs](https://github.com/DelureDev/AgentPort/actions/runs/53221415737/attempts/2) at `f6fe7a5` recorded the same byte counts. Each published archive includes its platform's full Core.

| Target | Base | Full |
| --- | ---: | ---: |
| Windows x64 | 8,537,088 | 8,753,664 |
| macOS ARM64 | 8,581,264 | 8,788,736 |
| Linux x64 | 9,675,704 | 9,844,904 |
| Linux ARM64 | 8,815,304 | 8,979,176 |

### Local workload measurements

| Sample | Windows x64 | Linux x64 |
| --- | ---: | ---: |
| Full executable in local SDK, bytes | 10,950,656 | 9,826,512 |
| 250-turn loop, ms | 6,728 | 5,076 |
| 500-turn loop, ms | 95,782 | 95,786 |
| Sum of 157 recovery intervals, ms | 13,734.645 | 13,656.273 |
| Test process peak working set or maximum RSS, bytes | 65,458,176 | 36,868,096 |
| Four installed Cores, warm / middle / final resident bytes in total | 72,945,664 / 72,962,048 / 72,970,240 | 54,202,368 / 54,202,368 / 54,202,368 |
| Handles or file descriptors at final sample, total | 656 | 40 |

The Windows GNU full executable grew by 585,216 bytes from the 10,365,440-byte 0.8.1 build. The published Linux x64 0.8.1 executable measured 9,304,152 bytes. Its build environment differed from this local Debian build.

The first loop interleaved 50 image operations and 50 pre-cancelled attempts, recreating the engine every ten turns. The final serialized record measured 712,239 bytes before encryption. The mixed loop produced 571 distinct effects without duplication, 1,157 synthetic provider requests and 497 compactions. Its largest snapshot was 2,111,436 bytes. The process peaks above belong to the mixed loop.

The installed test used four independent signed-out Cores. It checked 1,000 valid image refusals, 100 invalid image refusals, 1,000 session reads, four contended profile locks and four reopens. Samples were taken after 20, 125 and 250 valid requests per process. These are bounded observations on these hosts. They cannot establish production latency, long-term memory use or universal resource limits.

To reproduce both loops set `AGENTPORT_EXTENDED_WORKLOAD=1` for each of the following commands, then clear it. For the four-process test and interoperability checks use the [extended local checks](LOCAL-BUILD.md#extended-checks).

```sh
cargo test --manifest-path core/Cargo.toml --release --locked --bin agentport-core bounded_session_workload -- --nocapture
cargo test --manifest-path core/Cargo.toml --release --locked --bin agentport-core mixed_receipts_recover_without_duplicate_effects -- --nocapture
```

## Historical 0.8.1 results

December 29, 2026 · [Release workflow](https://github.com/DelureDev/AgentPort/actions/workflows/release.yml) · [Public installs](https://github.com/DelureDev/AgentPort/actions/workflows/quickstart.yml) · [Signature instructions](SIGNING.md)

## 0.8.1 source and local checks

| Check | Result | Coverage |
| --- | --- | --- |
| Windows Rust | Passed | 117 full, 103 base, 116 MCP-only and 104 memory-only unit tests in release mode. Three protocol tests per build, native stdio with MCP, native vault reopen run separately, formatting and Clippy on full and base with warnings denied. |
| Team controls | Passed | 34 team tests including isolated histories, exact grants, fresh consent for both roles, refusal and cancellation, shared and individual budgets, bounded repeats, denied escalation, lost MCP replies and changed catalogs. |
| Recovery | Passed | A separate process exited after approval, after a write, after recording its receipt and during a failed pair. Restart required new consent or a verified receipt as appropriate. A synthetic checkpoint generated by 0.8.0 preserved the completed report and retried only the missing member. |
| SDKs and tools | Passed | 26 Python tests, 22 Node tests, .NET harness, 73 packaging and workflow tests, 18 CLI tests and nine release-helper tests. |
| Installed Windows SDKs | Passed | Local wheel, npm and NuGet archives contained identical core bytes. Installed Python, JavaScript, compiled TypeScript and C# consumers, 21 example tests and offline MCP ran without sign-in. A valid plan for an unavailable tool failed with `permission_denied` before model access. |
| Upgrade | Passed | A new Python SDK with the signed 0.8.0 Windows runtime accepted basic team preflight and rejected new controls. The 0.8.0 SDK with the local 0.8.1 runtime retained basic team preflight and inspection. |
| Reference | Passed | 73 tests, consumer and packaging checks, Electron storage and transport, synthetic browser flow. |
| Dependencies | Passed | Cargo Audit, three npm audits, Actionlint and 246 bundled notices with zero missing items. |
| Real account | Not run | The release procedure uses offline providers. Account sign-in and real model requests are separate owner-operated checks. |

The local results describe source behavior. The [release workflow](https://github.com/DelureDev/AgentPort/actions/workflows/release.yml) checks package installation on four targets. The [signed manifest](SIGNING.md) identifies the release bytes. Package distribution uses GitHub Releases and a detached project signature. See [the release procedure](RELEASE.md) for what it covers.

A `routing_architect` requested `gpt-6-astra` at low effort for recovery and identity boundaries. The review informed the versioned checkpoint format. Two `routing_worker` roles requested `gpt-6.1-sol` at medium effort for isolated SDK and CLI changes. The lead integrated and retested both. A `routing_reviewer` requested `gpt-6.1-sol` at high effort found that the CLI accepted tool lists outside the core’s 1–64 range. Regression tests reproduced the issue. The corrected CLI rejects those plans before starting servers. Follow-up review passed, including failure checkpoints and immutable budget limits. The requested roles were accepted without fallback or separate runtime attestation.

The [release badge](assets/badges.svg) uses the existing IBM Plex Mono outlines, colors and size. Rendered and reviewed at 487 × 31 for both READMEs. SHA-256 `5c6015d4fb206216193326ca84fca1aebd14dc340d68b75e9908cb4b76fd45fb`. No Figma mapping.

## Historical 0.8.0 results

December 28, 2026 · [Release workflow](https://github.com/DelureDev/AgentPort/actions/workflows/release.yml) · [Teams](TEAMS.md) · [Signature instructions](SIGNING.md)

## 0.8.0 source and local checks

| Check | Result | Coverage |
| --- | --- | --- |
| Windows Rust | Passed | 99 full, 87 base, 98 MCP-only and 88 memory-only unit tests. Three protocol tests per build, native stdio where enabled, separate native vault reopen, formatting and Clippy on full and base with warnings denied. |
| Team orchestration | Passed | 16 synthetic tests cover parallel isolation, later review, mixed models, per-model accounting, model availability, rejected plans, context and token admission, coordinator tool access, cancellation races, partial successes and protected restart. |
| SDKs and tools | Passed | 24 Python tests, 19 Node tests, .NET harness, 73 packaging and workflow tests, 12 CLI checks and nine release-helper tests. |
| Installed Windows SDKs | Passed | All three local archives carried the same core. Installed Python, JavaScript, compiled TypeScript and C# checked the team capability, plan validation and inspection without model access. The installed consumer suite ran 15 example tests, including the sample team. Offline MCP exercised refusal, approval, validation and disconnect. |
| Reference | Passed | 73 tests, package checks, Electron and a synthetic browser flow. |
| Dependencies | Passed | Cargo Audit, three npm audits, Actionlint and 246 bundled notices with zero missing items. The original lockfile included an unused async Secret Service stack affected by [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html). Linux now selects only the synchronous encrypted store. The Linux native job also checks a synthetic credential saved with the previous attributes. |
| Real account | Not run | The release procedure uses offline providers. These tests establish orchestration behavior with synthetic outputs. They do not measure the performance of any real model or account. |

GitHub could not assign either macOS 26 job on two successive attempts during source verification. Both expired before running a step. The 0.8.0 build, installed SDK checks and public walkthrough use macOS 15 ARM64 with the same deployment target of 11.0 and the same tests.

Release artifacts are built separately on Windows x64, macOS ARM64, Linux x64 and Linux ARM64. Use the [release checks](https://github.com/DelureDev/AgentPort/actions/workflows/release.yml), [public installation checks](https://github.com/DelureDev/AgentPort/actions/workflows/quickstart.yml) and [signed manifest](SIGNING.md) to identify distributed bytes. The project signature is separate from Windows Authenticode and Apple Developer ID. No registry uploads or OS signatures are part of this release.

Two `routing_worker` roles requested `gpt-6.1-sol` at medium effort for SDK parity and independent Rust regression tests. The lead integrated and retested both. A `routing_reviewer` requested `gpt-6.1-sol` at high effort found that a concurrent limit error could override cancellation. A regression reproduced the failure. Cancellation now takes precedence after recording known results. Follow-up review passed, including Linux credential compatibility by inspection. These role settings were accepted without fallback or separate runtime attestation.

The [release badge](assets/badges.svg) uses the existing IBM Plex Mono outlines, colors and size. Rendered and reviewed at 487 × 31 for both READMEs. SHA-256 `9b2cc18caaaeeae220759786cf845acf498c299160c683962410c3675cc39853`. No Figma mapping.

## Historical 0.7.0 results

December 22, 2026 · [Release](https://github.com/DelureDev/AgentPort/releases/tag/v0.7.0) · [Usage and storage](USAGE.md) · [Signature instructions](SIGNING.md)

## Local results

| Check | Status | Evidence |
| --- | --- | --- |
| Windows development build | Passed | Rust full 83, base 71, MCP-only 82 and memory-only 72 unit tests, three protocol tests per build, native stdio and a separate native credential reopen. Formatting and Clippy on base and full builds passed with warnings denied. |
| SDKs | Passed | Python 23, TypeScript 18, .NET harness, tooling 73, agent CLI 10 and nine helper tests. Windows package installation exercised all three languages, saved-chat capability checks, token options, offline MCP and 13 examples. |
| Synthetic provider and restart | Passed | Cached input, absent and inconsistent usage, total and segment accounting, joint Ultra admission, warning thresholds, effective catalog window, encrypted snapshots, interrupted calls and recovery. No provider credentials or real inference were needed. |
| Reference | Passed | 73 tests, package checks, Electron and simulated browser. The first local Electron run lacked its separate dependencies. Installing its locked dependencies and rerunning passed. |
| Audits | Passed with warnings | npm audits found no vulnerabilities. Cargo Audit reported three unmaintained versions of `zbus_names`, `zvariant` and `zvariant_derive`. Those versions were absent from normal runtime dependency trees on all four targets. Actionlint passed. |
| Account | Not run | The default release does not request login or paid inference. Provider usage and catalog metadata are optional. No claim of live usage coverage. |

## Release preparation

The initial source checks waited over ten minutes for GitHub to assign either macOS 15 job. The native, installation and public walkthrough matrices now use the macOS 26 ARM64 runner. The native deployment target remains 11.0. All four targets still run the full checks.

The project signature covers the GitHub release assets as described in [SIGNING.md](SIGNING.md). Use the [release runs](https://github.com/DelureDev/AgentPort/actions/workflows/release.yml) and the published signed manifest to identify the exact build. Local package rehearsals are separate from the distributed bytes. No OS publisher signature, notarization or registry upload is included.

Two `routing_worker` roles requested `gpt-6.1-sol` at medium effort for encrypted chat snapshots and SDK parity. Both changes were integrated and tested. An independent `routing_reviewer` requested `gpt-6.1-sol` at high effort found that a first request could ignore the smaller catalog window and a crash could hide an unreported attempt. Both were fixed and covered by regression tests. Follow-up review passed. These were accepted role settings, without independent runtime model attestation or fallback.

The [release badge](assets/badges.svg) uses the existing IBM Plex Mono outlines, colors and size for 0.7.0. Rendered and reviewed at 487 × 31 for both READMEs. SHA-256 `b5f8bc4875ac359a3210bcf5eeb832dad10eabc10c17cf65f76925b6200c8901`. No Figma mapping.

## Historical 0.6.0 results

December 22, 2026 · [Release](https://github.com/DelureDev/AgentPort/releases/tag/v0.6.0) · [Signature instructions](SIGNING.md) · [Ultra](PROTOCOL.md#ultra) · [Run budgets](AGENT-RUNS.md#longer-tasks)

The [package source](https://github.com/DelureDev/AgentPort/commit/7aeaba029a0b74651e2680144929f97f24d19db8) is `7aeaba029a0b74651e2680144929f97f24d19db8`. The tag also includes installation pins, walkthrough updates and this report. The runtime, SDKs, native and packaging workflows and license match the package source. The signed manifest SHA-256 is `2f190c4c3f816e6c0bafb8439b1954fca87ae908b920967a73567bd089b25505`. The SHA-256 of `SHA256SUMS` is `a88152325caf684320bfece65663c07942e446fc57991a74b2ac3a3607143316`.

### Results

| Check | Status | Evidence |
| --- | --- | --- |
| [Native](https://github.com/DelureDev/AgentPort/actions/runs/50927206955) | Passed | Base and full builds on Windows x64, macOS ARM64, Linux x64 and Linux ARM64. Each target ran locked tests, protocol checks, stdio MCP and a native vault reopen. |
| [SDKs and reference](https://github.com/DelureDev/AgentPort/actions/runs/50927197587) | Passed | Python 22, Node 17, .NET harness, 47 packaging checks, nine CLI tests and three signature verifier tests. The reference passed 73 tests on Windows and Linux plus Windows Electron and synthetic browser checks. |
| [Packages](https://github.com/DelureDev/AgentPort/actions/runs/50928070529) | Passed | Twelve SDK archives. Four fresh runners installed the packages, checked the core and SDKs, exercised examples and offline MCP, and rehearsed npm installation. |
| Windows development build | Passed | Full, base, MCP-only and memory-only suites passed with 67, 55, 66 and 56 Rust unit tests respectively plus three protocol tests per build. Rustfmt, Clippy with warnings denied in base and full builds and a separate vault reopen passed. Local Python, JavaScript, TypeScript and C# consumers and 12 example tests passed. |
| Limits and recovery | Passed | The checked-in test ran 70 changing rounds. A separate copy of the test against the same implementation completed all 512 rounds and calls plus a final answer. Fixtures distinguished segment and model timeouts, paused before a fourth identical dispatch and required explicit resume. The tests used synthetic inputs. |
| Ultra | Passed on the pre-final local candidate | Windows x64 and Python 3.13 with owner consent. Plan grant, session reopen, effort catalog, two levels on the same prompt, streaming, follow-up, tool dispatch, two concurrent delegated tasks and synthesis passed. Local sign-out succeeded. The combined probe exited 1 because the separate Persistent experiment failed. |
| Persistent reasoning | Deferred | The provider rejected the experimental request with `invalid`. The owner excluded this feature. The final core omits it from the catalog and rejects explicit requests. SDKs also reject it without sending a generation request. Local encrypted checkpoints remain available. |
| Final candidate account check | Skipped | The two follow-up sessions reached signed-out startup and exited before sign-in. No final-candidate live generation or signed-out restart is claimed. Final package checks used offline fixtures. |
| Protocol 1 | Passed | Tests covered delegation isolation, event order, shared budgets, missing specialist results, explicit resume, catalog filtering and old checkpoints. The signed Windows 0.5.0 and 0.6.0 Python SDKs and cores also passed a signed-out check in both directions. The new SDK prevented unsupported options from reaching the old core. |
| MCP interoperability | Passed | The Windows release core negotiated with the official JS SDK over stdio and loopback Streamable HTTP. A refused echo made no call and the approved echo executed once on each transport. |
| Integrity | Passed | Node and OpenSSL verified the project signature. The signed manifest covers all twelve original CI archives, checksums, notices and four native digests. Each platform's three packages contained its exact Native output. |
| Independent packaging | Passed for runtime comparison | Packaging the trusted cores again on Windows reproduced the wheel and npm contents. NuGet XML matched after normalizing line endings and generated identifiers. DLL bytes differed, including the embedded debug paths. All four native digests and the signatures and IL bodies of 105 .NET methods matched. The signed files are the original CI outputs. |
| Dependencies and source | Passed with warnings | No npm audit vulnerabilities or open Dependabot alerts. Cargo Audit found no vulnerabilities. Three unmaintained packages, `zbus_names`, `zvariant` and `zvariant_derive`, were absent from the normal runtime dependency trees on all four targets. Gitleaks scanned a fresh clone, release logs and artifacts. |
| [Published downloads](https://github.com/DelureDev/AgentPort/releases/tag/v0.6.0) | Passed | GitHub published an immutable release at [36e50c4](https://github.com/DelureDev/AgentPort/commit/36e50c4b12814de5fb5f41d6f78b8ff9479a4a40). All 16 files matched the approved names, sizes and SHA-256 digests in the draft and over anonymous public downloads. Both clean checkouts passed both signature verifiers, Windows installed SDK checks, example and offline MCP checks and nine release-helper tests. |
| Public source ZIP | Passed | The tagged ZIP matched the public checkout for installation pins, helper, verifier, key and examples. All three SDKs installed on Windows x64. Python, JavaScript, TypeScript and C# declined redirected consent. All 12 example tests and the offline checks passed. |
| Other checks | Not run | Other accounts, every catalog combination, operating system publisher signatures, Apple notarization and registry publication. |

### Build sizes

Decimal MB. The base variant excludes MCP and memory.

| Target | Base | Full | Wheel | npm | NuGet |
| --- | ---: | ---: | ---: | ---: | ---: |
| win-x64 | 7.65 | 7.87 | 3.20 | 3.29 | 3.21 |
| osx-arm64 | 7.88 | 8.10 | 3.34 | 3.46 | 3.36 |
| linux-x64 | 8.90 | 9.09 | 3.72 | 3.82 | 3.73 |
| linux-arm64 | 8.13 | 8.30 | 3.45 | 3.60 | 3.46 |

### Release handoff

The [tag commit verification](https://github.com/DelureDev/AgentPort/actions/runs/50929527348) passed. The [public installation workflow](https://github.com/DelureDev/AgentPort/actions/runs/50929837035) records the per-platform results using v0.6.0 and its public download URLs. The independent reviewer also verified the signed download pins, public instructions and unchanged package inputs.

The [implementation PR](https://github.com/DelureDev/AgentPort/pull/17) passed all 13 checks. The [push build](https://github.com/DelureDev/AgentPort/actions/runs/50927197547) and manual Native run used the same merge commit. The temporary public artifact approval was removed after Packages accepted the Native input. Use a fresh download directory for 0.6.0.

The SDK implementation used `routing_worker` with `gpt-6.1-sol` at medium effort in a separate worktree. It preserved existing .NET signatures and added old-core guards. The read-only `routing_architect` with `gpt-6-astra` at low effort reviewed transport constraints and identified the need for local delegation. The read-only `routing_reviewer` with `gpt-6.1-sol` at high effort checked recovery, cancellation, budgets and compatibility. Review caught a test that expected the reserved-name error for chat despite chat rejecting all supplied tools first. The corrected test passed and follow-up review confirmed the fix. These role settings were requested and accepted without independent model attestation. No fallback.

The [release badge](assets/badges.svg) uses the existing IBM Plex Mono outlines and palette with a 0.6.0 label for the [English](../README.md) and [Russian](../README.ru.md) READMEs. SVG SHA-256 `d9fc60369a9ce2c9d00db0b6f58269c58615ec4280483e233eb3e38be1d4afd6`. Rendered and reviewed at 487 × 31. No Figma mapping.

## Historical 0.5.0 results

December 21, 2026 · [Release](https://github.com/DelureDev/AgentPort/releases/tag/v0.5.0) · [Signature instructions](SIGNING.md) · [Reasoning effort](PROTOCOL.md#reasoning-effort)

The [package source](https://github.com/DelureDev/AgentPort/commit/894e3276fbffd69a57dbc12151b0e9eb5987daef) is `894e3276fbffd69a57dbc12151b0e9eb5987daef`. The tag also includes the installation pins, walkthrough updates and this report. The runtime, SDKs, native and packaging workflows and license match the package source. The signed manifest SHA-256 is `9042f0b1ebb09f434b8fb8e8c4abe6696007a7cb473bd016238049f873d473f0`. The SHA-256 of `SHA256SUMS` is `45b5ddcaec844030d3a8aafdea3e82eace47da8bf17d67795a95d5f9143f5348`.

### Checks for 0.5.0

| Check | Status | Evidence |
| --- | --- | --- |
| [Native](https://github.com/DelureDev/AgentPort/actions/runs/50866627447) | Passed | Base and full builds on Windows x64, macOS ARM64, Linux x64 and Linux ARM64. Each target ran locked Rust tests, protocol checks, stdio MCP and a native vault reopen. |
| [SDKs and reference](https://github.com/DelureDev/AgentPort/actions/runs/50866622294) | Passed | Python 20, Node 15, .NET harness, 47 packaging checks, eight CLI tests and three signature verifier tests. The frozen reference passed 73 tests on Windows and Linux, plus Windows Electron and synthetic browser checks. |
| [Packages](https://github.com/DelureDev/AgentPort/actions/runs/50868191614) | Passed | Twelve archives, 244 notices and four installed-consumer jobs. Python, JavaScript, compiled TypeScript and C# checked the new capability, parameter errors and agent controls. The jobs also ran all eleven example tests, MCP approval, inventory examples, npm staging and offline checks. |
| Local Rust and packaging | Passed | Full, base, MCP-only and memory-only suites passed with 62, 50, 61 and 51 unit tests respectively plus three protocol tests per build. Rustfmt, Clippy with warnings denied in base and full builds, and a separate vault reopen passed. A Windows GNU build passed installed checks. |
| Protocol 1 | Passed | Synthetic profiles shared a model with different presets. Fixtures checked missing levels, defaults, old clients and checkpoints, malformed parameters, changed access, cancellation, provider rejection without retry, reset on the next chat turn and fixed effort through tool calls, the final answer and resume. Losing access blocked pending tools. On Windows, the signed 0.4.0 and 0.5.0 Python SDKs and cores also passed a signed-out cross-version check in both directions. The old core received no explicit-effort turn. |
| [Owner-operated check](RELEASE.md#owner-operated-check) | Passed | Windows x64, Python 3.13, installed local 0.5.0 candidate from the reviewed Git tree. Plan permission, session reopen, per-model catalog, the same prompt at two explicit levels, a streamed follow-up at provider defaults, synthetic function dispatch, fixed effort across rounds, sign-out and signed-out restart passed. Exit code 0. |
| MCP interoperability | Passed | The Windows release core negotiated with the official JS SDK over stdio and loopback Streamable HTTP. A refused echo made no call and the approved echo executed once on each transport. |
| Signing and integrity | Passed | The project key signed the manifest covering the exact CI archives and original core digests. Node and OpenSSL verified the signature. All three archives for each platform contained the matching Native executable. |
| Independent rebuild | Passed for runtime comparison | Repackaging the original cores on Windows reproduced the wheel and npm contents. NuGet XML matched after normalizing line endings and generated identifiers. DLL bytes differed, including debug paths. All four native digests and the .NET signatures and bodies of 101 methods matched. The signed files are the original CI outputs. |
| Dependencies and source review | Passed with maintenance warnings | No npm audit vulnerabilities or open Dependabot alerts. Cargo Audit found no vulnerabilities. Three unmaintained packages, `zbus_names`, `zvariant` and `zvariant_derive`, were absent from the normal runtime dependency trees on all four targets. Gitleaks scanned a fresh clone, release logs and artifacts. |
| [Published downloads](https://github.com/DelureDev/AgentPort/releases/tag/v0.5.0) | Passed | GitHub published an immutable release at [dc9b735](https://github.com/DelureDev/AgentPort/commit/dc9b735398b4e13a4dfff995022aafb0e24f636c). All 16 files matched the approved names, sizes and SHA-256 digests in the draft and over anonymous public downloads. Each clean checkout passed both signature verifiers, Windows installed SDK, example and offline MCP checks and nine release-helper tests. |
| Public source ZIP | Passed | On Windows x64, the tagged ZIP matched the public checkout for installation pins, helper, verifier and key. The three SDKs installed from the public release. Python, JavaScript, TypeScript and C# declined redirected consent. All eleven example tests and offline checks passed. |
| Other checks | Not run | Other accounts, remote revocation, every catalog combination, operating system publisher signatures, Apple notarization and registry publication. The live test used a local build. The distributed archives were tested offline. |

### Build sizes for 0.5.0

Decimal MB. Full release binaries are compared to the base variant without MCP or memory.

| Target | Base | Full | Wheel | npm | NuGet |
| --- | ---: | ---: | ---: | ---: | ---: |
| win-x64 | 7.56 | 7.78 | 3.17 | 3.26 | 3.18 |
| osx-arm64 | 7.83 | 8.02 | 3.31 | 3.43 | 3.33 |
| linux-x64 | 8.84 | 9.01 | 3.68 | 3.78 | 3.70 |
| linux-arm64 | 8.07 | 8.23 | 3.42 | 3.56 | 3.43 |

### Release handoff for 0.5.0

The [tag commit verification](https://github.com/DelureDev/AgentPort/actions/runs/50871821979) passed. The [tagged public installation workflow](https://github.com/DelureDev/AgentPort/actions/runs/50872220283) records the four platform results using the public release URLs and the pins in this checkout. The package job retained the same artifact when GitHub retried the macOS installation job after a runner capacity timeout.

The live catalog supplied ordered `supported_reasoning_levels[].effort` values and `default_reasoning_level` per model. The adapter keeps the default only when it is offered. Clients should fetch current choices and omit effort for automatic selection. The repository upload approval was removed after dispatching Packages. Use a fresh download directory for 0.5.0.

The runtime accepted `routing_worker` with `gpt-6.1-sol` at medium effort for the isolated SDK work and `routing_reviewer` with `gpt-6.1-sol` at high effort for independent read-only review. These were requested settings without separate runtime attestation. No fallback. The SDK changes preserved the previous .NET signatures. Review identified a streamed refusal that could lose the effort-specific error code. The lead corrected the mapping, added a parser fixture and retested the integrated source. Follow-up review confirmed the fix, signed pins, four wheel hashes, npm and .NET versions, Quickstart and release notes.

The [release badge](assets/badges.svg) uses the previous IBM Plex Mono outlines and palette with an updated 0.5.0 label for the [English](../README.md) and [Russian](../README.ru.md) READMEs. SVG SHA-256 `12b0f1f11bfc681df440996dc282a0dc6557c6eba4fa671b7a415e8c8cd8386d`. Rendered and reviewed at 487 × 31. No Figma mapping.

## Historical 0.4.0 results

December 21, 2026 · [Release](https://github.com/DelureDev/AgentPort/releases/tag/v0.4.0) · [Signature instructions](SIGNING.md) · [Agent recovery and fault tests](AGENT-VERIFICATION.md)

The [package source](https://github.com/DelureDev/AgentPort/commit/77b0db15949aa0ac1fbd602647d2306937451a19) is `77b0db15949aa0ac1fbd602647d2306937451a19`. The tag also includes the verified installation pins, walkthrough updates and the release report. The runtime, SDKs, native and packaging workflows and license match the package source. The signed manifest SHA-256 is `1db6df18a8f3531bd5aea036f721db86c22a15b24eeeb5b79a32d2a349c9681b`. The SHA-256 of `SHA256SUMS` is `9735f4556dcf2f667be68db1730f54685ded9ffe465870ac6e8aaa98682344b9`.

### Checks for 0.4.0

| Check | Status | Evidence |
| --- | --- | --- |
| [Native](https://github.com/DelureDev/AgentPort/actions/runs/50856056764) | Passed | Base and full release builds on Windows x64, macOS ARM64, Linux x64 and Linux ARM64. Each ran the locked Rust suites, protocol checks, stdio MCP test and native credential reopen. |
| [SDKs and reference](https://github.com/DelureDev/AgentPort/actions/runs/50856048773) | Passed | Python 19, Node 14, .NET harness, 47 packaging checks, seven demo tests and three signature verifier tests. The frozen reference passed 73 tests on Windows and Linux, plus Windows Electron and synthetic browser checks. |
| [Packages](https://github.com/DelureDev/AgentPort/actions/runs/50856797527) | Passed | Twelve archives, 244 notices and four installed-consumer jobs. Python, JavaScript, compiled TypeScript and C# checked signed-out startup, agent events, structured limits, inspection, cancellation and deletion. The jobs also ran all ten example tests, MCP approval, inventory examples, npm staging and offline checks. |
| Local Rust and packaging | Passed | Full, base, MCP-only and memory-only suites passed with 54, 42, 53 and 43 unit tests respectively plus three protocol tests per build. Rustfmt, Clippy with warnings denied in base and full builds, and a separate vault reopen passed. A Windows GNU source build passed installed checks. |
| [Owner-operated check](RELEASE.md#owner-operated-check) | Passed | Windows x64, Python 3.13, local 0.4.0 candidate from the same Git tree as the package source. Plan permission, session reopen, catalog, streaming, conversation context, synthetic function dispatch, follow-up, local sign-out and signed-out restart passed. Exit code 0. No subscription tier or account identifier recorded. |
| MCP interoperability | Passed | The Windows release core negotiated with the official JS SDK over stdio and loopback Streamable HTTP. A refused echo made no call and the approved echo executed once on each transport. |
| Signing and integrity | Passed | The project key signed the exact CI archives and original core digests. Node and OpenSSL verified the signature. All three archives for each platform contained the matching Native executable. |
| Independent rebuild | Passed for runtime equality | Repackaging the four original cores on Windows reproduced the wheel and npm contents. NuGet metadata and DLL bytes differed across builds, including debug paths. All four native digests and the .NET signatures and bodies of 99 methods matched. The signed files are the original CI outputs. |
| Dependencies and source review | Passed with maintenance warnings | No npm audit vulnerabilities or open Dependabot alerts. Cargo Audit found no vulnerabilities. Three unmaintained packages, `zbus_names`, `zvariant` and `zvariant_derive`, were absent from the normal runtime dependency trees on all four targets. Gitleaks scanned a fresh clone, release logs and artifacts. |
| [Published downloads](https://github.com/DelureDev/AgentPort/releases/tag/v0.4.0) | Passed | GitHub published `v0.4.0` as an immutable release at [90bebaf](https://github.com/DelureDev/AgentPort/commit/90bebaf94ce06ecfd92c15ed31167c15300b107e). All 16 assets matched the signed set by name, length and SHA-256 both in the draft and over anonymous public downloads. Each clean checkout passed Node and OpenSSL verification, Windows installed SDK, example and offline MCP checks and nine release-helper tests. |
| Other checks | Not run | Third-party accounts, remote revocation, every catalog model, operating system publisher signatures, Apple notarization and registry publication. The live check used a local build. The distributed archives were tested offline. |

### Build sizes for 0.4.0

Decimal MB. Full release binaries are compared to the base variant without MCP or memory.

| Target | Base | Full | Wheel | npm | NuGet |
| --- | ---: | ---: | ---: | ---: | ---: |
| win-x64 | 7.54 | 7.78 | 3.16 | 3.25 | 3.18 |
| osx-arm64 | 7.81 | 8.02 | 3.30 | 3.42 | 3.32 |
| linux-x64 | 8.82 | 9.00 | 3.68 | 3.78 | 3.69 |
| linux-arm64 | 8.05 | 8.21 | 3.41 | 3.56 | 3.43 |

### Release handoff for 0.4.0

The [tagged public installation workflow](https://github.com/DelureDev/AgentPort/actions/runs/50858136140) records the four platform results using the public URLs and the hashes in this checkout. The [tag commit verification](https://github.com/DelureDev/AgentPort/actions/runs/50857758758) passed. The repository upload approval was removed immediately after dispatching Packages. Use a fresh directory for future downloads to keep the 0.3.1 files and proofs separate.

The release review used the `routing_reviewer` role with `gpt-6.1-sol` at high effort for an independent read-only review of the release path. The runtime accepted the role without a fallback. Model and effort are the requested settings and were not separately attested. The reviewer found missing installed agent checks and identified the order required for signed pins. The lead enabled these checks on all four targets and separated the build version from the pinned public version. Follow-up reviews passed by inspection, including the final manifest hash, source, four Python pins, npm and .NET versions and documentation.

The release badge in the [English](../README.md) and [Russian](../README.ru.md) READMEs retains the original IBM Plex Mono outlines and palette. [Updated SVG](assets/badges.svg) SHA-256 `cd52eb9a1403b3c3a4bf16055461beae363b9fea2623896ad021ee63bbaa478d`. Rendered and reviewed at 487 × 31. No Figma mapping.

## Historical 0.3.1 results

The Public Beta source was reviewed on December 21, 2026. The [signed SDK archives](https://github.com/DelureDev/AgentPort/releases/tag/v0.3.1) are a GitHub prerelease. The [package commit](https://github.com/DelureDev/AgentPort/commit/a9d990c145651b9ae6fdd012fddc542dee6e8cb0) uses the same core tree and Native workflow as the [native build](https://github.com/DelureDev/AgentPort/commit/7ce533ea07af7e59168483c86d5299d28b20081b). The source tag predates the new install helper and first conversation examples. Use [the current walkthrough](../examples/first-chat.md) for those. The 0.3.1 runtime and signed archives are unchanged.

[Signature verification](SIGNING.md) · [Owner-operated account check](RELEASE.md#owner-operated-check) · [Security](../SECURITY.md) · [MCP guide](MCP.md)

### Checks for 0.3.1

| Check | Status | Evidence |
| --- | --- | --- |
| [Offline walkthrough](https://github.com/DelureDev/AgentPort/actions/runs/50690292235) | Passed | The interactive example ran against the published Python SDK on Windows x64, macOS ARM64 and Linux x64 and ARM64. Tests supplied terminal choices, verified refusal, one-time approval, the sample counts and disconnection, and checked that redirected input cannot start the tool. [Recording and transcript](../examples/README.md#recording-transcript) |
| [AI starter prompt](../README.md#build-with-ai) | Passed in one offline trial | A coding agent started with an empty app folder, the draft guides and the published Windows x64 SDK. The resulting Python desktop prototype passed five synthetic tests covering the preview, refusal, missing plan access, streaming, sign-out and safe errors. This was a trial of the instructions. Different assistants can produce different apps. No account or live model was used for the app tests. |
| [Native builds](https://github.com/DelureDev/AgentPort/actions/runs/50681428470) | Passed | Base and full release builds on four native runners. Per target, 31 base and 40 full unit tests, two protocol tests for each variant, a full stdio MCP process test and an explicit native vault test. |
| [SDK and reference checks](https://github.com/DelureDev/AgentPort/actions/runs/50681687991) | Passed | 18 Python tests, 12 Node tests, .NET harness and 42 package, notice and consumer checks. Three release verification tests check valid and tampered data. The archived 0.1 regression suite ran 73 tests on Linux and Windows, with additional Windows Electron and synthetic browser checks. |
| [Package and install jobs](https://github.com/DelureDev/AgentPort/actions/runs/50682123188) | Passed | Twelve archives, machine headers, exact package entries, binary identity, license inventory and SHA-256. All four fresh native consumers installed the SDKs and passed the MCP demo, all inventory examples and the local [npm staging checks](PACKAGING.md). |
| [Public SDK installation](https://github.com/DelureDev/AgentPort/actions/runs/50686746258) | Passed | Runners on Windows x64, macOS ARM64 and Ubuntu 22.04 x64 and ARM64 downloaded and verified the published packages without building Rust. Python, JavaScript, TypeScript and C# each declined redirected consent. The offline MCP check passed on every runner. |
| [Anonymous downloads](https://github.com/DelureDev/AgentPort/releases/tag/v0.3.1) | Passed | All 16 public files matched the approved digests. Node and OpenSSL verified the project signature. A clean Windows checkout passed installed SDK and inventory checks. The [examples ZIP](https://github.com/DelureDev/AgentPort/archive/5580ccc21a1b02d3de9281038a0c4ce876f85ddd.zip) also passed the documented installation and signed-out checks. |
| Local Windows | Passed | Rust GNU tests and Clippy with warnings denied in base and full builds. MCP-only and memory-only tests also passed. The source-only Python path, three-SDK host build with an explicit Cargo target, and downloaded release packages passed installed offline checks. The installer rejected missing prerequisites before sign-in. |
| MCP interoperability | Passed | The Windows release core connected to a synthetic server using the official JS SDK 1.32.3 on Node 24.15.0. Stdio and loopback Streamable HTTP with SSE negotiated 2025-11-25. Denial produced no execution. One approval produced one echo on each transport. |
| Security review | Passed within tested scope | Independent review covered first-run consent, workflow permissions and release verification. All twelve packaged quickstarts now match the reviewed SDK sources. Gitleaks 8.30.1 reported no secrets in the scanned Git history, workflow logs, repository metadata or extracted text from build artifacts. |
| Dependency checks | Passed with maintenance warnings | No npm audit vulnerabilities or open GitHub dependency alerts at review time. Cargo Audit 0.23.0 reported zero vulnerabilities. The lockfile includes unmaintained `zbus_names`, `zvariant` and `zvariant_derive`. They were absent from the normal runtime dependency trees on all four targets. |
| [Owner-operated live check](RELEASE.md#owner-operated-check) | Passed on Windows x64 | On December 21, 2026, the owner ran the earlier [0.3.1 Python candidate](https://github.com/DelureDev/AgentPort/commit/c0cc4fc68297a2109d7ef7cba10608f30c0c1dcd) with ChatGPT Plus. The check confirmed plan permission, session recovery in another core process, model discovery, streaming, conversation context, one local tool call and its follow-up, and local sign-out across restart. Exit code 0. |
| Scope of the live check | Limited | The signed archives were tested offline for this release. Core and Python runtime sources match the earlier candidate. Only PE timestamps and the CodeView identifier differed in the rebuilt Windows executable (24 bytes). The catalog returned nine entries. The test used the first model only. It did not independently verify remote revocation, every catalog entry, or a model-assisted MCP server call. |
| Signed release manifest | Passed | The project key signed the package and core digests. Both Node and OpenSSL verified the signature. The verifier checked the twelve archives and all four full executables. |
| External services, OS signing and registry publication | Not run | No real third-party MCP credential or public MCP endpoint tested. No Authenticode, Apple Developer ID, notarization or registry upload. See [launch checklist](RELEASE.md#before-publishing-binaries). |

A PowerShell fixture timed out on a Windows runner during the first native run. A portable Rust server now exercises the real process across all four targets. An earlier Windows run of the archived synthetic browser check also timed out in its final exercise. That check passed on the candidate commit with the original archived sources.

### Size and platform matrix for 0.3.1

Sizes use decimal megabytes. The base build excludes MCP and profile notes. Every release package includes a full executable for exactly one platform. Size reporting is advisory.

| Target | OS vault reopened | Base core | Full core | Python | Node | NuGet |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Windows x64, MSVC | Credential Manager | 7.25 | 7.44 | 3.03 | 3.12 | 3.05 |
| macOS 15 ARM64 | Keychain | 7.58 | 7.77 | 3.19 | 3.30 | 3.20 |
| Ubuntu 22.04 x64 | Temporary Secret Service | 8.57 | 8.72 | 3.56 | 3.65 | 3.57 |
| Ubuntu 22.04 ARM64 | Temporary Secret Service | 7.83 | 7.97 | 3.30 | 3.44 | 3.31 |

The four full executables have the same respective byte counts as 0.3.0. Their hashes changed. Always use the checksums for this version.

Installed consumers use Python 3.13, Node 24 with JavaScript and compiled TypeScript, and .NET 8. Tests cover a fresh signed-out profile, protected model access, clearing and shutdown. MCP checks exercise discovery, refusal without a handler and exactly one successful approved call. Synthetic model tests exercise the approval and follow-up loop with a real local HTTP tool server. These results do not establish compatibility with every server, OS patch level, runtime minimum or Linux distribution.

The SHA-256 digest of `SHA256SUMS` is `8604a2986a65b1c2e417a373466bcd1d10996be9e2457265de6d85bf1593263c`. Use a trusted copy of this record. The inventory covers 244 normal dependency packages and uses [pinned supplements](../sdks/license-supplements/README.md) for missing upstream archive notices. Review and scanning cannot guarantee the absence of vulnerabilities.

## Release automation handoff after 0.6.0

December 22, 2026. [Release procedure](RELEASE.md) · [Optional account tests](LIVE-CHECKS.md). The published 0.6.0 assets and tag are unchanged. The new workflow is for subsequent releases.

| Check | Status | Evidence |
| --- | --- | --- |
| Release orchestration | Passed locally | Actionlint 1.7.12 validated all workflows. The approval and completion shell conditions accepted the expected builds and rejected twelve invalid cases. The Python suite passed 73 tests including 16 release flow tests and 13 profile and consent tests. Simulations covered owner and source checks, stale or modified artifacts, exact pins, missing consent, retry after a tag push and retry after publication. |
| Offline tests | Passed | A Windows checkout ran default and explicit offline checks without a browser or model. The first example run used the source Python path without a native executable. A clean environment with the verified Windows wheel passed all 12 examples, including the actual inventory call. The native vault reopened a temporary synthetic record. |
| Packaging rehearsal | Passed locally | The four authenticated 0.6.0 cores were packaged again in an isolated checkout. All twelve archives, the full and native-only artifact layouts, npm staging, Windows installed consumers, and offline MCP passed. OpenSSL and Node independently verified the original signed manifest. The nine release helper tests passed with signed fixtures. The new anonymous download path checked all 16 published assets. The public installation reuse check accepted the verified tag tree and rejected a different tree. |
| Regression | Passed locally | Full, base, MCP-only and memory-only suites passed with 67, 55, 66 and 56 Rust unit tests plus three protocol tests per build. Rustfmt, Clippy on base and full builds, Python SDK 22 tests, TypeScript SDK 17 tests, .NET harness, TypeScript npm audit and relative documentation links passed. |
| Live and hosted checks | Not run | No real account connection, model inference, new key, signature, tag, artifact upload, release or workflow dispatch. The first approved release from the updated main branch must establish hosted timing and four-platform results. Queue times are external. |

The `routing_worker` role requested `gpt-6.1-sol` at medium effort for the isolated protected-profile implementation. The `routing_architect` role requested `gpt-6-astra` at low effort to review the signing boundary and artifact reuse. The `routing_reviewer` role requested `gpt-6.1-sol` at high effort for independent review. It found an interruption after tag creation could block retry. The coordinator now verifies the existing tag and release state, resumes the public workflow using its recorded run and checks for an existing PR. Follow-up review passed. These were accepted role settings without independent runtime model attestation. No fallback.

## Reproduce the checks

Use Rust 1.100.1 with rustfmt and Clippy, Python 3.13 with venv, Node.js 24 and .NET SDK 8. Run from the repository root. See [the workflow](../.github/workflows/native.yml) for Linux vault setup.

```sh
cargo fmt --manifest-path core/Cargo.toml --check
cargo clippy --manifest-path core/Cargo.toml --release --locked --all-targets -- -D warnings
cargo test --manifest-path core/Cargo.toml --release --locked --no-default-features
cargo test --manifest-path core/Cargo.toml --release --locked
cargo test --manifest-path core/Cargo.toml --release --locked native_vault_reopens -- --ignored
npm --prefix sdks/typescript ci --ignore-scripts
npm --prefix sdks/typescript test
node --test scripts/verify_release.test.mjs scripts/get_sdk.test.mjs
npm --prefix sdks/typescript audit --audit-level=moderate
python -m unittest discover -s sdks/python/tests
python -m unittest discover -s sdks/tests
python scripts/release.py plan
dotnet run --project sdks/dotnet/tests/Tests.csproj
```

The [first conversation workflow](../.github/workflows/quickstart.yml) also runs the download, cache and tampering tests with `AGENTPORT_TEST_FIXTURES=out` after fetching the signed assets. For a local run, use `node scripts/get_sdk.mjs node` first and set that environment variable before the Node tests. Without fixtures, the signed download test is skipped.

The isolated reference package requires Node.js 24.15+ within the 24.x line. Run `npm --prefix reference/v0.1 ci --ignore-scripts` and `npm --prefix reference/v0.1 run verify`. Windows Electron and synthetic browser checks are specified in [Verify](../.github/workflows/verify.yml). Follow the [release procedure](RELEASE.md) for package installation and optional owner testing.
