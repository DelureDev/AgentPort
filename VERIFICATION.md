# AgentPort 0.3.0 verification

December 20, 2026. Private release candidate. The native and package jobs used [30e217e](https://github.com/DelureDev/AgentPort/commit/30e217e8beaccc745c87e392bcde533d000f4130). The release documentation is maintained separately from those build inputs. [Owner-operated account check](RELEASE.md#owner-operated-check) · [Security](SECURITY.md) · [MCP guide](docs/MCP.md)

## Results

| Check | Status | Evidence |
| --- | --- | --- |
| [Native builds](https://github.com/DelureDev/AgentPort/actions/runs/50674131912) | Passed | Base and full release builds on four native runners. Per target, 31 base and 40 full unit tests, two protocol tests for each variant, a full stdio MCP process test and an explicit native vault test. |
| [SDK and reference checks](https://github.com/DelureDev/AgentPort/actions/runs/50674131895) | Passed | 18 Python tests, 12 Node tests, .NET harness and 19 package, notice and consumer checks. The archived 0.1 regression suite ran 73 tests on Linux and Windows, with additional Windows Electron and synthetic browser checks. |
| [Package and install jobs](https://github.com/DelureDev/AgentPort/actions/runs/50674738406) | Passed | Twelve archives, machine headers, exact package entries, binary identity, license inventory and SHA-256. All four fresh native consumers installed the SDKs and passed the MCP demo. |
| Local Windows | Passed | Rust GNU tests and Clippy with warnings denied in base and full builds. MCP-only and memory-only tests also passed. Independent package assembly used the same four native artifacts. Both the local and CI packages passed installation, MCP and offline checks. |
| MCP interoperability | Passed | The Windows release core connected to a synthetic server using the official JS SDK 1.32.3 on Node 24.15.0. Stdio and loopback Streamable HTTP with SSE negotiated 2025-11-25. Denial produced no execution. One approval produced one echo on each transport. |
| Security review | Passed within tested scope | Independent review identified a schema dialect mismatch and a policy reset on sign-out. Regression tests and a follow-up review covered both fixes. Gitleaks 8.30.1 reported no findings in the scanned release history, three candidate workflow logs and 76 text files from the archives. |
| Dependency checks | Passed with maintenance warnings | No npm audit vulnerabilities or open GitHub dependency alerts at review time. Cargo Audit 0.23.0 reported zero vulnerabilities. The lockfile includes unmaintained `zbus_names`, `zvariant` and `zvariant_derive`. They were absent from the normal runtime dependency trees on all four targets. |
| Live OAuth, model catalog, inference and revocation | Not run | Reserved for the owner. Requires an eligible account, workspace and region. No subscription allowance used by the automated checks. |
| External services, signing and publication | Not run | No real third-party MCP credential or public endpoint tested. Binaries are unsigned. No registry upload. See [launch checklist](RELEASE.md#before-any-future-public-launch). |

A PowerShell fixture timed out on a Windows runner during the first native run. A portable Rust server now exercises the real process across all four targets. An earlier Windows run of the archived synthetic browser check also timed out in its final exercise. That check passed on the candidate commit with the original archived sources.

## Size and platform matrix

Sizes use decimal megabytes. The base build excludes MCP and profile notes. Every release package includes a full executable for exactly one platform. Size reporting is advisory.

| Target | OS vault reopened | Base core | Full core | Python | Node | NuGet |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Windows x64, MSVC | Credential Manager | 7.25 | 7.44 | 3.03 | 3.12 | 3.05 |
| macOS 15 ARM64 | Keychain | 7.58 | 7.77 | 3.19 | 3.30 | 3.20 |
| Ubuntu 22.04 x64 | Temporary Secret Service | 8.57 | 8.72 | 3.55 | 3.65 | 3.57 |
| Ubuntu 22.04 ARM64 | Temporary Secret Service | 7.83 | 7.97 | 3.29 | 3.44 | 3.31 |

The prior multi-platform npm and NuGet archives were 12.78 and 12.37 MB respectively. The old Windows wheel was 2.92 MB. Full core growth relative to 0.2.0 ranges from 221,216 to 316,416 bytes.

Installed consumers use Python 3.13, Node 24 with JavaScript and compiled TypeScript, and .NET 8. Tests cover a fresh signed-out profile, protected model access, clearing and shutdown. MCP checks exercise discovery, refusal without a handler and exactly one successful approved call. Synthetic model tests exercise the approval and follow-up loop with a real local HTTP tool server. These results do not establish compatibility with every server, OS patch level, runtime minimum or Linux distribution.

The SHA-256 digest of `SHA256SUMS` is `962e7a2386660d7850a80a6a7c9dd449eca21d234e6f4ff0379153a4098868b3`. Use a trusted copy of this record. The inventory covers 244 normal dependency packages and uses [pinned supplements](sdks/license-supplements/README.md) for missing upstream archive notices. Review and scanning cannot guarantee the absence of vulnerabilities.

## Reproduce the checks

Use Rust 1.100.1 with rustfmt and Clippy, Python 3.13 with venv, Node.js 24 and .NET SDK 8. Run from the repository root. See [the workflow](.github/workflows/native.yml) for Linux vault setup.

```sh
cargo fmt --manifest-path core/Cargo.toml --check
cargo clippy --manifest-path core/Cargo.toml --release --locked --all-targets -- -D warnings
cargo test --manifest-path core/Cargo.toml --release --locked --no-default-features
cargo test --manifest-path core/Cargo.toml --release --locked
cargo test --manifest-path core/Cargo.toml --release --locked native_vault_reopens -- --ignored
npm --prefix sdks/typescript ci --ignore-scripts
npm --prefix sdks/typescript test
npm --prefix sdks/typescript audit --audit-level=moderate
python -m unittest discover -s sdks/python/tests
python -m unittest discover -s sdks/tests
dotnet run --project sdks/dotnet/tests/Tests.csproj
```

The isolated reference package requires Node.js 24.15+ within the 24.x line. Run `npm --prefix reference/v0.1 ci --ignore-scripts` and `npm --prefix reference/v0.1 run verify`. Windows Electron and synthetic browser checks are specified in [Verify](.github/workflows/verify.yml). Follow the [release procedure](RELEASE.md) for package installation and optional owner testing.
