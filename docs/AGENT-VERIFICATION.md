# Agent runs — pre-release verification and handoff

> Historical engineering results. See the [0.4.0 release checks](VERIFICATION.md#historical-040-results) for signed packages and platform testing.

Windows x64, December 21, 2026. Base `03593dc`. Runtime and tests through `0be026f`. [How to run](AGENT-RUNS.md) · [Integration instructions in Russian](AGENT-1C.ru.md) · [Public build history](VERIFICATION.md)

## Audit and implementation decisions

The original core serialized a single provider loop with one reverse-response slot. It allowed three tool batches and 16 calls, checked 1 MiB cumulative output and reconstructed the entire request on every turn. A fourth response could only finish. The 1C-MCP experiment used the same base. Its patch preserved defaults and whole-batch checks and added a useful 20-round regression. It only exposed budgets to Python, discarded task state on error and returned one undifferentiated budget code. The recorded 20 MCP calls shared one request ID. Preview and apply shared an operation key per change. The two actual changes had distinct keys.

1. **Budgets.** Adapted the patch and its test to shared Rust validation and all SDKs. Admission, tool counts, serialized bytes and provider limits have distinct recovery information. Only explicit resume authorizes another segment.
2. **Progress.** Negotiated events keep legacy readers working. Correlation uses run, segment request, round and call IDs. A reverse-response map supports two authorized independent reads. The ordinary path remains serial.
3. **Checkpoints.** In-memory by default. Opt-in encrypted atomic snapshots use the existing protected profile key, installation/account binding and exclusive profile lock. The journal indexes the original transcript. Crash recovery treats sent calls without saved receipts as unknown.
4. **Recovery.** Whole batches are validated before dispatch. Current authorization, notes and tool identity must match. A lost operation blocks new model requests until a host verifies and supplies the result. Unresolved actions are exempt from expiry.
5. **Context.** The model projection can reference identical prior outputs without deleting original data. No additional inference for compaction. Provider-specific opaque context rejection is terminal.
6. **Integration.** The terminal demo uses the Python SDK and a synthetic server or a trusted host configuration. The packaged consumer checks use a one-byte context budget to exercise the agent lifecycle offline.

## Checks on this source

| Check | Status | Evidence |
| --- | --- | --- |
| Rust release, locked | Passed | 54 full unit tests, 42 minimal, 53 MCP only, 43 memory only. Three process protocol tests per build. Stdio harness passed in both MCP builds. Native OS credential reopen passed separately. |
| Formatting and lint | Passed | Rustfmt check and Clippy with warnings denied for full and minimal configurations |
| Budget and event behavior | Passed | 20 successful sequential tool rounds plus final answer. Whole-batch limits, parallel correlation, event order, privacy, compaction, timeout, provider gate and explicit resume. |
| Crash and transport faults | Passed | Child exited without cleanup after dispatch, successful checkpoint and failed checkpoint. Additional I/O faults before send and after result. A loopback HTTP MCP server committed a change and dropped the reply. The receipt check found one write. Reusing the key with a fresh call ID was refused. |
| Recovery integrity | Passed | 20 real loopback MCP reads followed by a failed provider request. After reopening the encrypted store, the resumed provider body matched the interrupted one. Changed policy, schema, endpoint, account, missing server, tampering, retention and profile exclusion covered. |
| SDK suites | Passed | Python 19, TypeScript build and 14 tests, .NET 8 synthetic harness. Nested asynchronous Node callback regression included. |
| Packaging and consumers | Passed | 47 SDK/package tests, 9 release helper tests with signed local fixtures, 10 example tests using the installed wheel. Local build with 244 package notices and no missing items. Installed Python, JS, strict TypeScript and C# checks, MCP smoke, consent and inventory examples. Offline live-check script passed. |
| Reference and dependency checks | Passed | Frozen v0.1 typecheck, build, 73 tests and packed consumer. Current TypeScript npm audit reported zero vulnerabilities. |
| 1C-MCP compatibility | Passed offline | Stored trace verifier, seven regression cases and installed Python signature binding with the exact script options 20/64/600000. No execution of the write scenario. |
| External and other platform checks | Not run | Paid model, live 1C data, production, macOS/Linux builds, Electron/browser workflows, publishing and signing |

The test harness uses a synthetic provider, synthetic encryption keys for journal fault injection, real loopback MCP transport, separate native processes and a separate temporary OS vault test. It does not establish live model compatibility, recovery of arbitrary remote sessions or exactly-once effects.

## Reproduce locally

Use [build prerequisites](LOCAL-BUILD.md). On the test host the project toolchain was Rust GNU 1.100.1, Python 3.14.3, Node 24.15.0 and .NET SDK 8.0.428. Start with an empty `out/local`. The signed-fixture tests need existing signed assets under `out`. Keep those separate from the local output.

```powershell
cargo fmt --manifest-path core/Cargo.toml --check
cargo test --manifest-path core/Cargo.toml --release --locked
cargo test --manifest-path core/Cargo.toml --release --locked --no-default-features
cargo test --manifest-path core/Cargo.toml --release --locked --no-default-features --features mcp
cargo test --manifest-path core/Cargo.toml --release --locked --no-default-features --features memory
cargo test --manifest-path core/Cargo.toml --release --locked native_vault_reopens -- --ignored
cargo clippy --manifest-path core/Cargo.toml --release --locked --all-targets -- -D warnings
cargo clippy --manifest-path core/Cargo.toml --release --locked --no-default-features --all-targets -- -D warnings
python scripts/build_local.py --sdk all
python sdks/verify_install.py --local --agent out/local
python scripts/check_live.py --offline --packages out/local
python -m unittest discover -s sdks/python/tests
npm --prefix sdks/typescript test
dotnet run --project sdks/dotnet/tests/Tests.csproj
python -m unittest discover -s sdks/tests
$env:AGENTPORT_TEST_FIXTURES = "out"
node --test scripts/verify_release.test.mjs scripts/get_sdk.test.mjs
```

The local wheel, npm and NuGet archives are unsigned and retain the existing package version. `out/local/SHA256SUMS` records their digests. All three contained the identical core with SHA-256 `ed4ea8d1090a6593d9090532ec5313775e5114674756885e47033cc78bb5286d`. Rebuilds can differ. The installed Python environment is `out/agent-venv`. These outputs and `.tmp/agent-*.log` remain local and untracked.

## Review and next actions

| Role | Requested model and effort | Scope and outcome |
| --- | --- | --- |
| `routing_architect` | `gpt-6-astra` low | Independent read-only recovery, permission and replay review. Found interrupted failed-batch recovery and in-memory identity binding defects, authorization deadline and operation-key exposure issues. All four corrected. Follow-up review passed by inspection. |
| `routing_worker` | `gpt-6.1-sol` medium | SDKs and demo in separate worktree. SDK tests and synthetic demo passed. Missing installed core for the earlier inventory check was resolved by integration against the locally built wheel. |

The runtime accepted both named roles. Model and effort pairs above are requested role settings, without separate runtime attestation. No fallback. The lead integrated, corrected and retested the changes.

The next external step is an owner-operated test on an isolated, restored 1C fixture following the [integration instructions](AGENT-1C.ru.md). The existing write script has its own reservation files and single-request checks. To exercise cross-process recovery, adapt its host to preserve paths and check receipts across segment request IDs. Do not replay the original write on the occupied database. The 0.4.0 release process excludes live 1C testing.
