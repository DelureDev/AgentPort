# Testing AgentPort 1.0 in a desktop app

[Compatibility and migration](COMPATIBILITY.md) · [Verification results](VERIFICATION.md) · [Release procedure](RELEASE.md) · [Руководство на русском](GUIDE.ru.md)

Use a disposable app profile and synthetic inputs. Start without connecting an account. A passing fixture demonstrates the application's behavior under that input. Only the owner can choose to exercise a real account, and availability can vary by model and plan.

## Choose a build

- **From source**, use the [local build instructions](LOCAL-BUILD.md) and build all SDKs from a single reviewed revision. Keep unsigned packages on the build host.
- **For the [published prerelease](https://github.com/DelureDev/AgentPort/releases/tag/v1.0.0-rc.1)**, use [the checks below](#verify-the-published-candidate). Its version is `1.0.0-rc.1`, spelled `1.0.0rc1` in Python.
- The stable [one-step download](SIGNING.md#download-and-verify-in-one-step) still targets 0.8.1. Do not mix the SDK or bundled executable from another distribution into the application.

## Verify the published candidate

Use Git, Python 3.13 with pip and venv, Node.js 24 with npm and .NET SDK 8. The supported targets are Windows x64, macOS ARM64 and Linux x64 or ARM64 with glibc 2.35 or later. Use `py -3.13` or `python3` in place of `python` if needed.

Get the annotated tag and its parent in a fresh directory. Compare the commit, package source and [public key fingerprint](SIGNING.md#verify-before-installing) with a trusted record before running any code.

```sh
git clone --branch v1.0.0-rc.1 --depth 2 https://github.com/DelureDev/AgentPort.git AgentPort-rc1
cd AgentPort-rc1
git rev-parse HEAD
git rev-parse HEAD~1
```

The first revision is the [reviewed commit](https://github.com/DelureDev/AgentPort/commit/e0e4a828ea35da170478545d84aa6a17d6cdc33f) `e0e4a828ea35da170478545d84aa6a17d6cdc33f`. The second is the [package source](https://github.com/DelureDev/AgentPort/commit/f6fe7a52c7002d1a903e673b3a54ce2bbab6a685) `f6fe7a52c7002d1a903e673b3a54ce2bbab6a685`. The review adds only the manifest descriptor. Stop on any mismatch.

**To run the checks in temporary directories**, open a fresh terminal at the root of the tagged checkout. The original RC1 verifier creates a temporary .NET CLI home. On Windows, .NET can add its tools directory to your user `PATH` even though the directory is later removed. Disable [first-use changes](https://learn.microsoft.com/en-us/dotnet/core/tools/dotnet-environment-variables#dotnet_add_global_tools_to_path) in that terminal before running `--public`.

The last setting prevents a shared C# compiler from holding temporary files open. In PowerShell, run these commands.

```powershell
$env:DOTNET_ADD_GLOBAL_TOOLS_TO_PATH = '0'
$env:DOTNET_GENERATE_ASPNET_CERTIFICATE = '0'
$env:UseSharedCompilation = 'false'
```

In Bash or Zsh, use `export DOTNET_ADD_GLOBAL_TOOLS_TO_PATH=0 DOTNET_GENERATE_ASPNET_CERTIFICATE=0 UseSharedCompilation=false`.

Then run the following in the same terminal.

```sh
npm --prefix sdks/typescript ci --ignore-scripts
python scripts/verify_candidate.py --public
```

The verifier downloads all 16 assets, checks the release, signature and embedded runtimes, then installs and tests the three SDKs for this host. Expect `PASS signed public prerelease and installed SDKs` followed by the reviewed commit. The tests use synthetic data without ChatGPT sign-in or model calls.

**To keep the packages for an application**, download the [16 release assets](https://github.com/DelureDev/AgentPort/releases/tag/v1.0.0-rc.1) into a new `out` directory in the same tagged checkout. Put `agentport-release.json` and `agentport-release.sig` in `out/proofs/`. Put the twelve SDK archives, `SHA256SUMS` and `THIRD_PARTY_NOTICES.md` in `out/packages/`. Exclude GitHub's automatic source archives. Preserve filenames and bytes.

```sh
python scripts/verify_candidate.py --out out
```

This command verifies the saved files without installing them. Require `PASS signed candidate inventory, descriptor and embedded Core hashes` with the same commit before installing a verified archive for your platform in a fresh environment. You can also run `python scripts/check_live.py --offline --packages out/packages` to try the Python wheel in a temporary environment. See the [release checks and limits](VERIFICATION.md#published-release-candidate).

## Exercise an application

To try the [catalog walkthrough](../examples/agent-sessions/README.md) with the verified downloads, copy the three archives for [your platform](GUIDE.md#install-the-sdk) into a new `out/local/` in the tagged checkout. Leave the originals in `out/packages/`. Use the walkthrough's install commands without rebuilding. The default examples use a synthetic catalog of 17 pencils.

Then exercise the same cases in the host's own workflow. Keep one result per application, SDK, platform and build. A wrapper around the sample does not count as an independent application.

| Scenario | What to check |
| --- | --- |
| First launch and upgrade | Confirm the expected package version, a successful signed-out startup and a clean shutdown. Check a previous text-only integration before enabling new commands. Handle missing flags and unknown model metadata separately. |
| Images | Use a generated test image. Reject unsupported and oversized inputs before transmission. Make capture and transmission separate actions. Exclude image bytes and Base64 from logs, histories and recovery exports. |
| Search | Begin with isolated research and an invented public query. Show evidence of completed search calls and render citations beside the correct Unicode text. Keep links inert until the user chooses one. Handle missing completion evidence without silently retrying. |
| Permissions | Deny a harmless lookup, change the proposed arguments, then approve exactly one lookup. Verify only the approved call executed. Instructions embedded in an image, a page or a tool result cannot authorize a different action. |
| Interruption | Cancel while waiting for permission and during streaming. Stop output, [wait for Core readiness](PROTOCOL.md#check-whether-the-core-is-free) and check that stale events cannot change the next view. Verify a late approval causes no new effect. |
| Recovery | Use a synthetic tool with a receipt counter. Interrupt after dispatch and before returning the result. Inspect the saved turn, verify its receipt independently, reconcile the result, then resume explicitly. Confirm a single effect after restart. |
| Privacy and budgets | Reopen with the correct profile, then verify denial under a different profile or owner. Exercise a small local budget and incomplete usage. Check that deleting a test session leaves unrelated data intact. |

For a combined scenario, pass only a selected text observation from an image into a session. Grant the catalog lookup, request separately approved research, compare the results and reopen the saved turn after a restart. Confirm the application still works when search is unavailable. Follow the [optional account procedure](LIVE-CHECKS.md) only if a real provider call is intended and authorized.

## Report a result

Record the build SHA or signed tag, platform, SDK, synthetic scenario, expected and actual behavior, a reproducible sequence and one status per check. Use **Passed** for observed success, **Failed** for a reproduced defect, **Blocked** for an unmet prerequisite and **Not run** for an unattempted check. Include counts of external actions and recoveries where relevant. Report each open defect with severity, owner and retest outcome.

Keep credentials, callback URLs, account details, paths, prompts, personal images, raw replies, journals and CI logs out of public reports. Follow [private vulnerability reporting](../SECURITY.md#report-a-security-issue) for security issues. The [desktop threat model](AgentPort-threat-model.md) and [host review](INTEGRATION.md) provide scope for an independent assessment of the actual integration.

## Release evidence

Record independent security findings and fixes separately from internal code reviews. Collect reports from multiple independent applications before declaring the 1.x contract stable. Check each release's exact downloaded packages on all four targets. A PR build, registry rehearsal or earlier version cannot substitute for those results.
