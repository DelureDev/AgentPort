# AgentPort 0.3.1 verification

> For the **unreleased local agent build**, see the [agent test results, technical audit and handoff](AGENT-VERIFICATION.md). The historical release results below refer to the public 0.3.1 build.

Public Beta source reviewed on December 21, 2026. The [signed SDK archives](https://github.com/DelureDev/AgentPort/releases/tag/v0.3.1) are a GitHub prerelease. The [package commit](https://github.com/DelureDev/AgentPort/commit/a9d990c145651b9ae6fdd012fddc542dee6e8cb0) uses the same core tree and Native workflow as the [native build](https://github.com/DelureDev/AgentPort/commit/7ce533ea07af7e59168483c86d5299d28b20081b). The source tag predates the new install helper and first conversation examples. Use [the current walkthrough](../examples/first-chat.md) for those. The runtime and signed archives are unchanged.

[Signature verification](SIGNING.md) · [Owner-operated account check](RELEASE.md#owner-operated-check) · [Security](../SECURITY.md) · [MCP guide](MCP.md)

## Results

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

## Size and platform matrix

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
dotnet run --project sdks/dotnet/tests/Tests.csproj
```

The [first conversation workflow](../.github/workflows/quickstart.yml) also runs the download, cache and tampering tests with `AGENTPORT_TEST_FIXTURES=out` after fetching the signed assets. For a local run, use `node scripts/get_sdk.mjs node` first and set that environment variable before the Node tests. Without fixtures, the signed download test is skipped.

The isolated reference package requires Node.js 24.15+ within the 24.x line. Run `npm --prefix reference/v0.1 ci --ignore-scripts` and `npm --prefix reference/v0.1 run verify`. Windows Electron and synthetic browser checks are specified in [Verify](../.github/workflows/verify.yml). Follow the [release procedure](RELEASE.md) for package installation and optional owner testing.
