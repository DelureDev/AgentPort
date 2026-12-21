# Release procedure

AgentPort 0.5.0 includes [signed SDK downloads](https://github.com/DelureDev/AgentPort/releases/tag/v0.5.0). A source tag, a signed binary release and package registry uploads are separate decisions. The following steps prepare an unpublished candidate. Keep older tags and drafts intact. Do not publish without explicit owner approval.

## Control access to build artifacts

GitHub Actions artifacts in a public repository can be downloaded by signed-in readers. Treat uploading one as distributing the binary. Pull request checks still build and test each target. Public pushes and pull requests do not upload executables.

For an unpublished build, use a private build repository under the maintainer's control. Verify that it contains the exact reviewed sources, workflows and lockfile. Only use its trusted `main` branch. Keep private artifacts and drafts out of public workflows.

For a **public** artifact build, complete the [binary distribution checklist](#before-publishing-binaries) first. After explicit owner approval, set the repository variable `AGENTPORT_PUBLIC_CI_BINARIES` to `approved`, manually dispatch Native and then Packages on `main`, and remove the variable immediately afterwards. Both runs produce downloadable files before any GitHub Release. Removing the variable does not retract existing uploads. Never rerun private-era workflows in public. The original event can retain its previous visibility. Start a fresh run of the reviewed workflow.

## Build the native runtimes

1. Review the [changes](../CHANGELOG.md), [host checklist](INTEGRATION.md), [security model](../SECURITY.md), [licensing](THIRD_PARTY_NOTICES.md) and [verification matrix](VERIFICATION.md).
2. Run [Native](https://github.com/DelureDev/AgentPort/actions/workflows/native.yml) on `main`. The workflow pins Rust 1.100.1, builds with `--locked --release` on each supported OS and architecture, runs the Rust and stdio tests, and reopens a temporary credential in the native vault. Save the successful run ID.
3. Start [Packages](https://github.com/DelureDev/AgentPort/actions/workflows/packages.yml) on `main` with that ID as `native_run`. It checks the source repository, workflow path, event, successful conclusion and Git object IDs of both the core tree and native workflow. It accepts a prior successful run only when both objects match.
4. The build job assembles four Python wheels, four platform-specific npm tarballs and four RID-specific NuGet packages. It checks architecture headers, executable identity across SDKs, the license inventory, package metadata and SHA-256. Four fresh runners install the resulting packages and run Python, JavaScript, compiled TypeScript and C# consumers. They also [rehearse the npm entry package](PACKAGING.md) without a registry. Each job checks MCP discovery, refusal, approved execution, agent events and recovery controls, and the offline inventory example. Confirm all jobs and [Verify](https://github.com/DelureDev/AgentPort/actions/workflows/verify.yml) passed.
5. Download the `packages` artifact into an empty `out/packages` directory. Keep the exact downloaded bytes. NuGet and tar metadata can differ across independent builds.

```sh
gh run download NATIVE_RUN_ID --dir out/cores
gh run download PACKAGE_RUN_ID --name packages --dir out/packages
npm --prefix sdks/typescript ci --ignore-scripts
python sdks/package_release.py --verify-only
python sdks/verify_install.py --agent out/packages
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

After signing, update the download helper, its tests, the four Python hashes, the .NET example and the First conversation workflow together. Test the pins with the signed files. If the tag includes these pins, record both the package commit and the tag. Confirm that the core, SDKs, native and packaging workflows and license are unchanged. Run the public download matrix after publication.

The v1 signing identity is a non-exportable, signing-only Windows CNG key in the owner's user profile. The private key never enters the repository or CI. Other software running with the same account privileges could still use it. Protect the signing computer. The one-time `-InitializeKey` operation refuses an existing identity. A lost or compromised key requires a reviewed replacement, a new key name and version, independent fingerprint distribution and a notice about affected releases. Preserve prior verification material.

## Owner-operated check

The live check is optional for offline engineering. See the [verification report](VERIFICATION.md#results) for the tested release and scope. Use an eligible account you control. Review [usage and credit settings](https://chatgpt.com/settings/usage) before and after the test. The script installs only the matching verified wheel in a temporary environment. It uses a fresh app profile and never asks for account secrets.

From a trusted checkout with the [verified candidate files](SIGNING.md), run the following in a terminal.

```powershell
py -3.13 scripts/check_live.py
```

On macOS or Linux, substitute `python3`. Type `CONNECT` only if you wish to open the browser. Confirm `auth.openai.com`, the app name **AgentPort release check**, the personal account and intended workspace. The script verifies the plan grant, reopens a persistent session when available and fetches the visible catalog.

Type `TEST` to authorize the same short prompt at two advertised effort levels, a follow-up at provider defaults and a read-only sample lookup with explicit effort across rounds. A maximum of seven inference calls can consume plan allowance and extra credits. The model may decline a tool or phrase its answer differently. Review the reported stage before repeating a failed test. Press Enter to skip either step. The script attempts sign-out on exit from the live path. If it reports uncertainty, disconnect manually in ChatGPT settings.

For the additional Ultra check, run `py -3.13 scripts/check_live.py --ultra` instead. With the same explicit confirmations it also checks two concurrent specialists, ordered answers, events and final synthesis. This uses up to eleven generation requests in total. The selected profile must offer Ultra.

Record only the version, platform, date, pass/fail stage and safe error code. Do not attach account identifiers, model output, browser history, requests or credentials.

## Prepare a draft

1. Verify the origin and visibility. Compare the candidate runtime and SDK trees to the successful builds. Inspect all remote refs, author metadata, Actions logs and assets. Scan a fresh clone using `gitleaks git --redact --log-opts=--all .` and check the lockfile with `cargo audit --file core/Cargo.lock`. Review all findings.
2. Create a **draft** targeting the reviewed source commit. If an approved version tag exists, confirm its peeled commit first. Preserve existing published bytes. Attach exactly sixteen files, the twelve SDK archives, generated notices, `SHA256SUMS` and two signature files. Never upload local backups, profile data, caches or developer toolchains.
3. Compare every uploaded digest with its approved local file. Download the sixteen assets again into clean package and proof directories, [verify signatures and checksums](SIGNING.md), and rerun the installation checks. Confirm the release is still a draft with no publication date. A public source repository does not make draft assets public.

## Before publishing binaries

- Obtain the owner's explicit approval. Review the [live check results](VERIFICATION.md), [OpenAI integration requirements](https://developers.openai.com/siwc/token-sharing-open-source), [host obligations](INTEGRATION.md) and [dependency notices](THIRD_PARTY_NOTICES.md), including the objc2 declaration. Repeat the account check if relevant runtime behavior changed.
- Review platform signing requirements and Apple notarization. This release has a detached project signature only. Authenticate the public key fingerprint over a channel independent of the download. Document the exact approved package source and the release tag. Preserve the distinction if later commits only change documentation.
- Confirm private reporting, secret scanning and push protection. Keep [confidential reporting instructions](../SECURITY.md#report-a-security-issue) available. Require approval for external contributor workflows. Maintain least-privilege tokens and actions pinned to full revisions.
- Protect `main` and version tags from forced updates and deletion. Require the SDK, both reference jobs and `native-check` on pull requests. The latter runs the full matrix for changes to native inputs. Only approved main builds supply release artifacts.
- Once an approved release is published, test all downloads and signatures anonymously from a clean checkout. Use a second account only with its owner's permission. Verify every operating system and architecture in the CI matrix before any separate registry decision.
