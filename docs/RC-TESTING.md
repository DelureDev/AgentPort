# Testing AgentPort 1.0 in a desktop app

[Compatibility and migration](COMPATIBILITY.md) · [Verification results](VERIFICATION.md) · [Release procedure](RELEASE.md) · [Руководство на русском](GUIDE.ru.md)

Use a disposable app profile and synthetic inputs. Start without connecting an account. A passing fixture demonstrates the application's behavior under that input. Only the owner can choose to exercise a real account, and availability can vary by model and plan.

## Choose a build

- **From source**, use the [local build instructions](LOCAL-BUILD.md) and build all SDKs from a single reviewed revision. Keep unsigned packages on the build host.
- **For a published candidate**, follow [candidate verification](RELEASE.md#verify-an-already-published-candidate) from its exact annotated tag. Install the matching verified wheel, npm archive or NuGet package in a fresh environment. The version is `1.0.0-rc.1`, spelled `1.0.0rc1` in Python.
- The stable [one-step download](SIGNING.md#download-and-verify-in-one-step) still targets 0.8.1. Do not mix the SDK or bundled executable from another distribution into the application.

## Exercise an application

Start with the [catalog walkthrough](../examples/agent-sessions/README.md), then exercise the same cases in the host's own workflow. Keep one result per application, SDK, platform and build. A wrapper around the sample does not count as an independent application.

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
