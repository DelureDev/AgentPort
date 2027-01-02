# Release procedure

[Release workflow](../.github/workflows/release.yml) · [Local coordinator](../scripts/release.py) · [Verify the signature](SIGNING.md) · [Previous results](VERIFICATION.md)

Release checks run without a ChatGPT account, browser or inference. The two owner decisions are whether to distribute build artifacts and whether to publish a specific verified draft. The default command makes no changes.

```powershell
py -3.13 scripts/release.py plan
```

To verify existing signed files under `out/cores`, `out/packages` and `out/proofs`, run `py -3.13 scripts/release.py verify-local` with the tools below. It checks signatures, installed SDKs, the stable pins or candidate descriptor and the offline walkthrough. It does not sign, dispatch a workflow or publish anything.

## Choose the release channel

The reviewed source determines the channel. The only accepted versions are a canonical `X.Y.Z` release or `X.Y.Z-rc.N` with a positive, unpadded candidate number. There is no CLI switch to promote one channel to another. Example RC metadata is `1.0.0-rc.1` for Core, npm, NuGet, the tag suffix and signed manifest, and [`1.0.0rc1` for Python](https://packaging.python.org/en/latest/specifications/version-specifiers/#pre-releases), including the wheel and its metadata. Source and lock versions must agree. Keep the four public download pins unchanged in the source PR.

| Step | Stable | Release candidate |
| --- | --- | --- |
| Review branch after signing | `release/VERSION-downloads` updates the four installation pins | `release/VERSION-candidate` adds only `release/agentport-candidate.json` |
| Reviewed commit | The installation pins bind the stable manifest | The sole parent is the approved source. The descriptor binds the project, RC version, source SHA and exact signed manifest SHA-256. |
| Draft and publication | Stable, marked latest on publication | [Prerelease](https://cli.github.com/manual/gh_release_create) with `--latest=false` at both steps |
| Public installation evidence | First conversation workflow followed by the pins PR | [Public release candidate workflow](../.github/workflows/candidate.yml) on the exact annotated tag. No pins PR, PR check reuse or stable promotion. |

A candidate and a later stable release each require their own source review, artifact approval, signed bytes, exact publication approval and installation evidence. A candidate number in the repository or a successful rehearsal confers no distribution authority.

## Before publishing binaries

1. Merge the reviewed source through the protected `main` branch. Update runtime and SDK versions, changelog, notices, documentation and any version-specific fixtures in that source PR. Keep the download helper, its tests, Python requirements and the .NET example pinned to the previous public release until signing. The public walkthrough resolves its npm filename from the helper. It exercises the installed version even during this transition.
2. Review [host obligations](INTEGRATION.md), [security](../SECURITY.md), [license supplements](THIRD_PARTY_NOTICES.md) including the objc2 declaration, and [platform signing](SIGNING.md). Keep the detached project signature distinct from Windows Authenticode, Apple Developer ID and notarization. Authenticate the public key fingerprint independently.
3. Check source history, remote refs, authors, dependencies and CI logs. Confirm private vulnerability reporting, secret scanning, push protection, external contributor workflow approval and protection against force updates and deletion of main and version tags. Keep required PR checks for `sdk`, both reference jobs and `native-check`. Review audit warnings and all findings before distribution.
4. Use a fresh, **dedicated** Windows checkout of the exact approved main commit with no `out` directory. Keep notes outside it. Use the owner's GitHub CLI login and existing Windows signing identity. Required tools include PowerShell 7.4+, Python 3.13, Node.js 24, .NET 8, Rust 1.100.1, Git, GitHub CLI with dispatch URLs, Cargo Audit, Gitleaks and OpenSSL. Install the TypeScript dev dependencies with `npm --prefix sdks/typescript ci --ignore-scripts` for standalone local verification. Draft preparation installs them automatically.

## Source pull request checks

For applicable pull requests, [Native](../.github/workflows/native.yml) builds and installs all three SDKs on each target before `native-check` can pass. These jobs run the signed-out examples, resource samples, MCP interoperability, Python staging, [signed 0.8.1 compatibility and storage rehearsal](COMPATIBILITY.md#reproduce-the-offline-matrix). They discard local packages with the runner. [First conversation](../.github/workflows/quickstart.yml) separately exercises the stable public pins. Review all applicable results, including the job summaries. A successful PR cannot replace the signed package checks or authorize artifact distribution.

## Control access to build artifacts

Public repository artifacts are downloadable by signed-in readers before publication. Obtain explicit owner permission for that distribution. For private work, keep builds local or in a separately authorized private environment. Pull requests and ordinary pushes never upload native executables. No global upload variable needs to be set or cleared.

The coordinator passes the approved 40-character main commit to the [Release workflow](../.github/workflows/release.yml). It checks the ref, exact revision, repository owner and triggering actor. It uses read-only repository permissions and pinned actions. Only this approved dispatch can request uploads from the reusable native workflow. Never run untrusted source on the signing machine.

## Build the native runtimes

Run this once from the dedicated checkout after approval. The command uploads downloadable CI artifacts, signs locally, pushes the channel-specific review branch and creates a GitHub **draft**.

```powershell
py -3.13 scripts/release.py draft --approve-artifacts --notes ..\release-notes.md
```

- Native and SDK/reference verification run in parallel. The four targets are Windows x64, macOS ARM64, Linux x64 and Linux ARM64. Native checks cover base and full builds, locked tests, protocol, stdio and native vault reopen. Review the size summaries in Actions.
- A single packaging job produces four wheels, four npm archives and four NuGet packages from those cores. The `candidate` artifact contains the four executables, fourteen package files and `build.json` with source and run identifiers. Four fresh runners install the exact package bytes, run the examples, rehearse npm staging and exercise offline MCP. An uploaded artifact alone cannot qualify for signing.
- The coordinator waits for the entire Release run, checks repository, workflow, branch, owner, event, SHA and result, and validates the artifact ID, SHA-256, expiry and exact archive layout. It scans the checkout, checks Cargo advisories and scans logs and downloaded files with redaction.
- After signing, the coordinator creates the review branch above, binds the verified manifest, pushes that branch, dispatches Verify and verifies the draft downloads while Verify runs. It records the verification run and review commit in `out/draft.json`. Keep this checkout and its evidence through publication. Review the draft, logs, notes, all sixteen file digests and the difference between the package commit and review commit.

### Reuse and recovery

- For an SDK-only change, append `--reuse-run RUN_ID` to the draft command. The donor must be a successful, unexpired owner-dispatched Release on main. The runner compares the ancestor's core, Cargo configuration, Rust toolchain files, native and release workflows and provenance helper with the current tree. Any change requires a fresh native build. Packages and all four installation tests run again. Older standalone Native and Packages run IDs are ineligible.
- If the exact source already has a successful Release run, append `--run RUN_ID` in a clean checkout to consume its verified candidate directly. This also works after rerunning only a failed job in Actions. Keep failed attempts for inspection. Never combine unrelated artifacts or replace an existing tag.
- If the signing, branch push or draft upload was interrupted, first inspect the printed Actions URL, local output, remote branch, draft and tag. Do not start a second publication or overwrite a partial draft. A verified draft and its local receipts can continue at publication. The coordinator stops on a conflicting source, existing version tag during preparation or mismatched assets.
- If publication stops after the tag push, rerun the same publication command with the approved review commit. The coordinator only reuses an annotated tag pointing at that exact revision. An already published immutable release is rechecked without editing it. The public workflow receipt and any existing stable pins PR are reused. Inspect any failed job before rerunning it.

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

After explicit approval to publish, run the following in the same checkout with the full reviewed release commit printed by the draft step.

```powershell
py -3.13 scripts/release.py publish --approve-publication FULL_REVIEW_COMMIT
```

The coordinator creates the annotated tag, checks its remote target, publishes to the source version's channel, dispatches that channel's public installation matrix and checks all 16 downloads anonymously. For a stable release it opens a pins PR after those checks pass. Merge it under the normal branch protections. The PR can reuse the public installation result only when the successful tagged run and immutable release point at the same head and the PR merge tree is identical. Otherwise it runs all platforms again. No package registry uploads are performed.

### Verify an already published candidate

Use a trusted checkout of the exact annotated RC tag with its parent available. Confirm the [public key](SIGNING.md) independently. With all sixteen downloaded assets arranged under `out/packages` and `out/proofs`, the first command verifies the local files without installing them. The second runs the public end-to-end check with temporary downloads and installed consumers. For that check install the TypeScript compiler dependencies as described above. Run it only after publication.

For `v1.0.0-rc.1`, set the [two temporary .NET environment variables](RC-TESTING.md#verify-the-published-candidate) before `--public`. The original tagged tools predate the fix that prevents a temporary tools directory from being added to the user's Windows `PATH`.

```sh
python scripts/verify_candidate.py --out out
python scripts/verify_candidate.py --public
```

The [verifier](../scripts/verify_candidate.py) checks the tag and descriptor-only commit, release metadata for public downloads, manifest signature, inventory and Core digests inside all twelve archives. Only then can it exercise the installed clients and offline consent checks. Each of the four runners performs this verification independently. The receipt is `out/candidate.json` in the coordinator checkout. Keep it separate from `out/quickstart.json` and the tracked descriptor. A draft cannot satisfy the public check. Resolve failed installations before recommending the candidate.

## Owner-operated check

[Account and inference checks](LIVE-CHECKS.md) are optional and separate from the release. They never block building, signing or publishing. Record skips honestly. Keep account identifiers, model outputs, browser history, requests and credentials out of release logs.
