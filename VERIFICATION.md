# AgentPort 0.2.0 verification

Candidate checks on December 20, 2026. **Private draft.** No real sign-in, paid request or user account was used to verify this Rust release. Historical account tests on the 0.1 TypeScript connector do not establish the behavior of 0.2.

## Evidence

| Check | Result | Scope |
| --- | --- | --- |
| [Native build](https://github.com/DelureDev/AgentPort/actions/runs/50668677461) | Passed | Commit `2cda5cf`. Four native builds. Each passed 29 Rust unit tests, two real stdio process tests and a separate OS vault round trip with a disposable key. |
| [SDK and regression jobs](https://github.com/DelureDev/AgentPort/actions/runs/50669151174) | Passed | Commit `b74e10a`. Python, Node and .NET wrappers, plus the historical 73-test suite, package allowlist and Windows Electron integration in isolation. |
| [Package and install jobs](https://github.com/DelureDev/AgentPort/actions/runs/50669326745) | Passed | Commit `b74e10a`. Same native tree. Six archives, license inventory, binary equality and checksums. Four fresh native installation jobs. |
| Local Windows | Passed | Rust formatting, release tests, Clippy with warnings denied, native Credential Manager, 15 Python SDK tests, 12 release utilities tests, 10 Node tests and the .NET synthetic harness. Independent package assembly and fresh installs of the CI archives. |
| Security review | Passed within tested scope | Independent review found secret-filter, refresh-recovery, tool snapshot, stream ordering and shutdown defects. Fixes received regression coverage and a source re-review. Gitleaks 8.30.1 reported no findings in the reviewed release history and three candidate workflow logs. |
| Dependencies | Passed with maintenance warnings | Cargo Audit 0.23.0 reported zero known vulnerabilities across 362 locked dependencies. Three unmaintained-package notices cover `zbus_names`, `zvariant` and `zvariant_derive`. They are absent from the four release dependency trees. No open GitHub dependency alerts at review. |
| Live OAuth, catalog, inference and remote revocation | Not run | Reserved for the [owner-operated check](RELEASE.md#owner-operated-check). Requires a supported account, workspace and region. |
| Public reporting, publisher signatures and registries | Not run | Private candidate. See the [launch checklist](RELEASE.md#before-any-future-public-launch). |

## Native coverage

| Native target | Vault reopened | Python | JS | TypeScript | .NET 8 |
| --- | --- | --- | --- | --- | --- |
| Windows x64, MSVC | Credential Manager | Pass | Pass | Pass | Pass |
| macOS 15 ARM64 | Keychain | Pass | Pass | Pass | Pass |
| Ubuntu 22.04 x64 | Temporary Secret Service | Pass | Pass | Pass | Pass |
| Ubuntu 22.04 ARM64 | Temporary Secret Service | Pass | Pass | Pass | Pass |

CI consumers use Python 3.13, Node 24 and .NET SDK 8. Tests do not establish every OS patch level, distribution or runtime minimum. Each isolated consumer verifies a signed-out profile, rejection of model access without a grant, clearing state and releasing the child. No real credentials are supplied. Protocol, model, callback and tool behavior use synthetic fixtures. The package checks confirm architecture and byte identity across all three SDKs.

The SHA-256 digest of the candidate `SHA256SUMS` file is `6b4b9d92d901fb4b398bcde7c2bd2f6b173f2cbb7e485e17d3e9dff55be4870f`. Use a trusted copy of this record. The inventory covers 244 normal dependency packages and uses [pinned supplements](sdks/license-supplements/README.md) for missing upstream archive notices. Security scanning and source review cannot guarantee absence of vulnerabilities.

## Reproduce the checks

Use Rust 1.100.1 with rustfmt and Clippy, Python 3.13 with venv, Node.js 24 and .NET SDK 8. Run from the repository root. See [the workflow](.github/workflows/native.yml) for Linux vault setup.

```sh
cargo fmt --manifest-path core/Cargo.toml --check
cargo clippy --manifest-path core/Cargo.toml --release --locked --all-targets -- -D warnings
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
