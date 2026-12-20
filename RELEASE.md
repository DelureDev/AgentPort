# Releasing AgentPort

Version 0.1.0 targets GitHub source distribution and an attached npm-compatible archive. The package keeps `private: true`. Publishing to the npm registry requires a separate decision about scope ownership, registry credentials and provenance.

## Prepare a candidate

1. Review the [changes](CHANGELOG.md), [host obligations](INTEGRATION.md), [security policy](SECURITY.md), MIT license, dependency notices and any changes in service requirements.
2. Follow [verification](VERIFICATION.md) on a clean checkout. Require green [Windows and Linux jobs](https://github.com/DelureDev/AgentPort/actions/workflows/verify.yml) for the exact commit. Rebuild and compare the tarball digest in a second checkout with the same toolchain.
3. Inspect the history and author metadata of every ref that will become visible, including pull requests, issues, workflow logs, artifacts and release assets. Run a redacting scanner such as `gitleaks git --redact --log-opts=--all .` in a fresh clone of the release repository. Review any finding before upload. Never push a mirror or local backup refs.
4. Tag the reviewed commit with an annotated version tag. Attach only the verified `agentport-connector-0.1.0.tgz` and `SHA256SUMS` to a draft release. Compare the downloaded bytes, local checksums and GitHub asset digests. A checksum detects differences. It cannot authenticate an untrusted source on its own.
5. Keep visibility and the release draft unchanged until the owner completes the check below and approves publication. If the code changes, repeat the checks against a new candidate.

## Owner-operated check on Windows

Use a trusted checkout of the candidate, Node.js 24.15+ within the 24.x line, npm 11 and an eligible account you control. Review [usage and credit settings](https://chatgpt.com/settings/usage) before and after the check. Install dependencies if needed.

```sh
npm ci --ignore-scripts
npm --prefix tests/electron ci
```

Place the two verified release assets in the checkout root. Do not repack over the downloaded archive. For a local candidate without assets, create both with `npm run release:pack`. To exercise the flow with synthetic credentials only, run `npm run verify:live -- --simulate`.

To test a real connection, the owner runs the following command outside CI.

```sh
npm run verify:live
```

Keep the terminal open. Consent prompts appear in a separate **AgentPort Release Check** window. If the terminal says it is waiting for approval, use **Alt+Tab** to switch to that window. The first prompt must appear both at sign-in and after the restart. The simulated flow skips these prompts.

- **Connect.** Review the disclosure and select **Continue with ChatGPT**. Check the browser origin, app name **AgentPort Release Check**, workspace and permissions. Never share a sign-in URL. The test stores credentials in a disposable OS-protected profile.
- **Exercise.** After a restart, the check requests the catalog and offers its first visible model. It asks for approval before each model request. The expected five calls cover a streamed turn, a follow-up that should return 42, one read-only time conversion and its result of 720 seconds, and a stream cancelled on first text. Even cancelled requests can consume usage. The tool has no file or network access. The check attempts sign-out on completion or cancellation.
- **Confirm.** A successful run requires a revocation acknowledgment, a second restart with no active session and local refusal of a catalog request. The check never replays a revoked credential. Verify the app's status in ChatGPT settings. Disconnect it there if necessary, particularly after any error or forced termination.

The launcher deletes the temporary profile on normal exit. A crash or forced termination may leave files under the system temporary directory. If cleanup fails, close the test and remove only its own disposable profile after reviewing access. Record the archive SHA-256, runtime versions and the three stage results privately. On failure retain only a sanitized error code. Do not attach account identifiers or screenshots.

## At public launch

Only the repository owner can authorize the visibility change. The following actions do not change visibility. Some controls are unavailable on a private personal repository with the current plan.

1. Once available, enable [private vulnerability reporting](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately). Confirm receipt notifications and verify the reporting link from a non-maintainer account. Keep the [fallback](SECURITY.md#report-a-security-issue) available until then.
2. In GitHub security settings, verify Dependabot alerts and security updates, secret scanning and push protection. Review active alerts and restrict Actions to read-only by default. Require approval for external contributors' workflows.

```sh
gh api -X PUT repos/DelureDev/AgentPort/private-vulnerability-reporting
gh api repos/DelureDev/AgentPort/private-vulnerability-reporting
gh api repos/DelureDev/AgentPort --jq .security_and_analysis
```

3. Protect `main` with a [branch rule](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches) requiring both `connector (ubuntu-latest)` and `connector (windows-latest)` checks. Block deletion and force pushes. Verify the effective rules and protect version tags.
4. Verify the public landing page and issue templates. Confirm the draft tag, checksums and approval before publishing the release. Test a fresh checkout and archive installation as an outside user.
