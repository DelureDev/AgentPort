# Release procedure

[Release workflow](../.github/workflows/release.yml) · [Local coordinator](../scripts/release.py) · [Verify the signature](SIGNING.md) · [Previous results](VERIFICATION.md)

Release checks run without a ChatGPT account, browser or inference. The two owner decisions are whether to distribute build artifacts and whether to publish a specific verified draft. The default command makes no changes.

```powershell
py -3.13 scripts/release.py plan
```

To verify existing signed files under `out/cores`, `out/packages` and `out/proofs`, run `py -3.13 scripts/release.py verify-local` with the tools below. It checks signatures, installed SDKs, download pins and the offline walkthrough. It does not sign, dispatch a workflow or publish anything.

## Before publishing binaries

1. Merge the reviewed source through the protected `main` branch. Update runtime and SDK versions, changelog, notices, documentation and any version-specific fixtures in that source PR. Keep the download helper, its tests, Python requirements and the .NET example pinned to the previous public release until signing. The public walkthrough resolves its npm filename from the helper. It exercises the installed version even during this transition.
2. Review [host obligations](INTEGRATION.md), [security](../SECURITY.md), [license supplements](THIRD_PARTY_NOTICES.md) including the objc2 declaration, and [platform signing](SIGNING.md). Keep the detached project signature distinct from Windows Authenticode, Apple Developer ID and notarization. Authenticate the public key fingerprint independently.
3. Check source history, remote refs, authors, dependencies and CI logs. Confirm private vulnerability reporting, secret scanning, push protection, external contributor workflow approval and protection against force updates and deletion of main and version tags. Keep required PR checks for `sdk`, both reference jobs and `native-check`. Review audit warnings and all findings before distribution.
4. Use a fresh, **dedicated** Windows checkout of the exact approved main commit with no `out` directory. Keep notes outside it. Use the owner's GitHub CLI login and existing Windows signing identity. Required tools include PowerShell 7.4+, Python 3.13, Node.js 24, .NET 8, Rust 1.100.1, Git, GitHub CLI with dispatch URLs, Cargo Audit, Gitleaks and OpenSSL. Install the TypeScript dev dependencies with `npm --prefix sdks/typescript ci --ignore-scripts` for standalone local verification. Draft preparation installs them automatically.

## Control access to build artifacts

Public repository artifacts are downloadable by signed-in readers before publication. Obtain explicit owner permission for that distribution. For private work, keep builds local or in a separately authorized private environment. Pull requests and ordinary pushes never upload native executables. No global upload variable needs to be set or cleared.

The coordinator passes the approved 40-character main commit to the [Release workflow](../.github/workflows/release.yml). It checks the ref, exact revision, repository owner and triggering actor. It uses read-only repository permissions and pinned actions. Only this approved dispatch can request uploads from the reusable native workflow. Never run untrusted source on the signing machine.

## Build the native runtimes

Run this once from the dedicated checkout after approval. The command uploads downloadable CI artifacts, signs locally, pushes the pins branch and creates a GitHub **draft**.

```powershell
py -3.13 scripts/release.py draft --approve-artifacts --notes ..\release-notes.md
```

- Native and SDK/reference verification run in parallel. The four targets are Windows x64, macOS ARM64, Linux x64 and Linux ARM64. Native checks cover base and full builds, locked tests, protocol, stdio and native vault reopen. Review the size summaries in Actions.
- A single packaging job produces four wheels, four npm archives and four NuGet packages from those cores. The `candidate` artifact contains the four executables, fourteen package files and `build.json` with source and run identifiers. Four fresh runners install the exact package bytes, run the examples, rehearse npm staging and exercise offline MCP. An uploaded artifact alone cannot qualify for signing.
- The coordinator waits for the entire Release run, checks repository, workflow, branch, owner, event, SHA and result, and validates the artifact ID, SHA-256, expiry and exact archive layout. It scans the checkout, checks Cargo advisories and scans logs and downloaded files with redaction.
- After signing, the coordinator creates `release/VERSION-downloads`, updates and tests the installation pins, pushes that branch, dispatches Verify and verifies the draft downloads while Verify runs. It records the verification run and pin commit in `out/draft.json`. Keep this checkout and its evidence through publication. Review the draft, logs, notes, all sixteen file digests and the difference between the package commit and pin commit.

### Reuse and recovery

- For an SDK-only change, append `--reuse-run RUN_ID` to the draft command. The donor must be a successful, unexpired owner-dispatched Release on main. The runner compares the ancestor's core, Cargo configuration, Rust toolchain files, native and release workflows and provenance helper with the current tree. Any change requires a fresh native build. Packages and all four installation tests run again. Older standalone Native and Packages run IDs are ineligible.
- If the exact source already has a successful Release run, append `--run RUN_ID` in a clean checkout to consume its verified candidate directly. This also works after rerunning only a failed job in Actions. Keep failed attempts for inspection. Never combine unrelated artifacts or replace an existing tag.
- If the signing, branch push or draft upload was interrupted, first inspect the printed Actions URL, local output, remote branch, draft and tag. Do not start a second publication or overwrite a partial draft. A verified draft and its local receipts can continue at publication. The coordinator stops on a conflicting source, existing version tag during preparation or mismatched assets.
- If publication stops after the tag push, rerun the same publication command with the approved pin commit. The coordinator only reuses an annotated tag pointing at that exact revision. An already published immutable release is rechecked without editing it. The public workflow receipt and existing PR are reused. Inspect any failed job before rerunning it.

## Sign the approved build

The local coordinator invokes `scripts/sign_release.ps1` only on Windows. The existing `AgentPort.Release.v1` key is non-exportable and signing-only in the owner's Windows profile. No key material goes to Actions. Other software running with the same account privileges could use the key. Protect the signing computer. Never initialize a key as part of a release. A lost or compromised identity requires a reviewed replacement, a new key version, separate fingerprint distribution and a notice about affected releases.

The signer compares core bytes in all SDKs with the original native outputs and signs a manifest covering the archives, notices, checksums and four core digests. Both Node and OpenSSL check the signature. For an independent packaging comparison with the same cores, run the following in a fresh output directory.

```sh
python sdks/package_release.py --cores out/cores --output out/independent
python sdks/package_release.py --verify-only --output out/independent
```

Compare native digests and package contents. NuGet metadata, debug paths and archive timestamps can vary. Always distribute the approved original outputs.

## Prepare a draft

A complete draft contains exactly 16 assets. These are twelve SDK archives, `THIRD_PARTY_NOTICES.md`, `SHA256SUMS`, `agentport-release.json` and `agentport-release.sig`. No workflow logs, raw cores, profiles or local receipts are attached. The coordinator downloads the draft into a new temporary directory and compares every name, size and digest. It verifies the signature and installed consumers again.

After explicit approval to publish, run the following in the same checkout with the full reviewed pin commit printed by the draft step.

```powershell
py -3.13 scripts/release.py publish --approve-publication FULL_PIN_COMMIT
```

This creates the annotated tag, checks its remote target, publishes a stable release, dispatches the public installation matrix and checks all 16 downloads anonymously. The coordinator opens a pins PR after those checks pass. Merge it under the normal branch protections. The PR can reuse the public installation result only when the successful tagged run and immutable release point at the same head and the PR merge tree is identical. Otherwise it runs all platforms again. No package registry uploads are performed.

## Owner-operated check

[Account and inference checks](LIVE-CHECKS.md) are optional and separate from the release. They never block building, signing or publishing. Record skips honestly. Keep account identifiers, model outputs, browser history, requests and credentials out of release logs.
