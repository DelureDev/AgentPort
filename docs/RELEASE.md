# Release procedure

AgentPort 0.3.1 is a private draft. Keep the repository private, preserve prior tags and drafts, and leave registry publication disabled. The steps below describe how to reproduce and verify the candidate.

## Build the native runtimes

1. Review the [changes](../CHANGELOG.md), [host checklist](INTEGRATION.md), [security model](../SECURITY.md), [licensing](THIRD_PARTY_NOTICES.md) and [verification matrix](VERIFICATION.md).
2. Run [Native](https://github.com/DelureDev/AgentPort/actions/workflows/native.yml) on `main`. The workflow pins Rust 1.100.1, builds with `--locked --release` on each supported OS and architecture, runs the Rust and stdio tests, and reopens a temporary credential in the native vault. Save the successful run ID.
3. Start [Packages](https://github.com/DelureDev/AgentPort/actions/workflows/packages.yml) on `main` with that ID as `native_run`. It checks the source repository, workflow path, event, successful conclusion and Git object IDs of both the core tree and native workflow. It accepts a prior successful run only when both objects match.
4. The build job assembles four Python wheels, four platform-specific npm tarballs and four RID-specific NuGet packages. It checks architecture headers, executable identity across SDKs, the license inventory, package metadata and SHA-256. Four fresh runners install the resulting packages and run Python, JavaScript, compiled TypeScript and C# consumers. They also [rehearse the npm entry package](PACKAGING.md) without a registry. Each job checks MCP discovery, refusal, approved execution and the offline inventory example. Confirm all jobs and [Verify](https://github.com/DelureDev/AgentPort/actions/workflows/verify.yml) passed.
5. Download the `packages` artifact into an empty `out/packages` directory. Keep the exact downloaded bytes. NuGet and tar metadata can differ across independent builds.

```sh
gh run download NATIVE_RUN_ID --dir out/cores
gh run download PACKAGE_RUN_ID --name packages --dir out/packages
npm --prefix sdks/typescript ci --ignore-scripts
python sdks/package_release.py --verify-only
python sdks/verify_install.py out/packages
python scripts/check_live.py --offline
```

For a base-only build use `cargo build --manifest-path core/Cargo.toml --release --locked --no-default-features`. Select individual modules with `--features mcp` or `--features memory` in addition to that flag. Release packages always contain the full runtime. Native CI reports byte counts for both variants and compares each full executable to 0.3.0. Size notices are advisory. Review growth and compressed package sizes without blocking a release solely on size.

For an independent build, download the trusted native artifacts before they expire, preserving the four RID directories. Use Python 3.13, Node 24, .NET SDK 8 and Cargo 1.100.1.

```sh
python sdks/package_release.py --cores out/cores --output out/independent
python sdks/package_release.py --verify-only --output out/independent
```

Compare the four reported native digests with the approved candidate. Do not mix cores from different source revisions. Repeat the affected jobs for any runtime, packaging, lockfile or SDK change.

## Sign the approved build

Use a clean checkout at the exact Packages commit with the original artifacts from the approved runs. A later documentation commit can change the examples directory and cause the signer to reject the checkout. Check each GitHub run's repository, event, branch, conclusion, commit and input run ID. Record the **full Packages commit**. Compare the native and packaging inputs to that commit and review any difference. The signing tool checks local trees and bytes. It relies on the operator to establish which workflows produced them.

The owner uses PowerShell 7.4+ on Windows, Python 3.13 and Node 22+. With an empty or absent `out/proofs`, run the following, substituting the approved SHA.

```powershell
./scripts/sign_release.ps1 -SourceCommit FULL_PACKAGES_COMMIT
node scripts/verify_release.mjs
```

The signer checks the committed public key, package inventory, checksums and byte equality of each core across all three SDKs and its Native output. It writes `agentport-release.json` and `agentport-release.sig` and verifies them with Node. [Verify independently](SIGNING.md) before uploading. Keep the approved artifacts unchanged.

The v1 signing identity is a non-exportable, signing-only Windows CNG key in the owner's user profile. The private key never enters the repository or CI. Other software running with the same account privileges could still use it. Protect the signing computer. The one-time `-InitializeKey` operation refuses an existing identity. A lost or compromised key requires a reviewed replacement, a new key name and version, independent fingerprint distribution and a notice about affected releases. Preserve prior verification material.

## Owner-operated check

The live check is optional for offline engineering. See the [verification report](VERIFICATION.md#results) for the tested release and scope. Use an eligible account you control. Review [usage and credit settings](https://chatgpt.com/settings/usage) before and after the test. The script installs only the matching verified wheel in a temporary environment. It uses a fresh app profile and never asks for account secrets.

From a trusted checkout with the [verified draft files](SIGNING.md), run the following in a terminal.

```powershell
py -3.13 scripts/check_live.py
```

On macOS or Linux, substitute `python3`. Type `CONNECT` only if you wish to open the browser. Confirm `auth.openai.com`, the app name **AgentPort release check**, the personal account and intended workspace. The script verifies the plan grant, reopens a persistent session when available and fetches the visible catalog.

Type `TEST` to authorize two short synthetic chat turns and a read-only sample lookup. A maximum of six inference calls can consume plan allowance and extra credits. The model may decline a tool or phrase its answer differently. Review the reported stage before repeating a failed test. Press Enter to skip either step. The script attempts sign-out on exit from the live path. If it reports uncertainty, disconnect manually in ChatGPT settings.

Record only the version, platform, date, pass/fail stage and safe error code. Do not attach account identifiers, model output, browser history, requests or credentials.

## Prepare the private draft

1. Verify the origin and visibility. Compare the candidate runtime and SDK trees to the successful builds. Inspect all remote refs, author metadata, Actions logs and assets. Scan a fresh clone using `gitleaks git --redact --log-opts=--all .` and check the lockfile with `cargo audit --file core/Cargo.lock`. Review all findings.
2. With the repository still private, create a **draft** targeting the reviewed commit. Preserve all prior tags and drafts. Do not push a new tag or publish. Attach exactly sixteen files, the twelve SDK archives, generated notices, `SHA256SUMS` and two signature files. Never upload local backups, profile data, caches or developer toolchains.
3. Compare every uploaded digest with its approved local file. Download the sixteen assets again into clean package and proof directories, [verify signatures and checksums](SIGNING.md), and rerun the installation checks. Ensure the repository is private and the release is still a draft.

## Before any future public launch

- Obtain the owner's explicit approval and complete the live check. Review the [current OpenAI integration requirements](https://developers.openai.com/siwc/token-sharing-open-source), the complete host app and license notices, including the objc2 declaration.
- Reassess OS publisher signing and macOS notarization for the distribution channel. Review the project key, independent fingerprint distribution and build provenance. The preview has a detached signature only.
- Verify private reporting delivery, secret scanning and push protection where available. Keep [confidential reporting instructions](../SECURITY.md#report-a-security-issue) available. Require approval for external contributor workflows. Maintain least-privilege tokens and actions pinned to full revisions.
- Protect `main` and version tags from forced updates and deletion. Require applicable SDK, reference and native checks. Recheck effective settings after any visibility change, then verify the public repository and downloads from outside the maintainer account.
- Changing repository visibility, publishing a GitHub release and uploading to a package registry are separate decisions.
