# Upgrading from 0.8.1 and the proposed 1.x contract

[Public download guide](GUIDE.md) · [Capabilities](CAPABILITIES.md) · [Protocol](PROTOCOL.md) · [Evidence](VERIFICATION.md)

**0.8.1 remains the public stable baseline.** The 1.0 release candidate is for testing the proposed contract. Use a matched SDK and Core from the same package. Mixed pairs below are compatibility tests. Do not copy an executable into an installed application as an upgrade procedure.

## Upgrade a desktop host

1. Preserve the existing application name and profile. Close the prior client before opening the same profile. Keep the original application available for rollback and follow the application's backup policy. Never export authentication records into a troubleshooting bundle.
2. Install the candidate in a separate, clean environment. Verify the [signed tag and downloads](RELEASE.md#verify-an-already-published-candidate) when available. For internal development use a [local build](LOCAL-BUILD.md). Source builds are unsigned.
3. Exercise signed-out startup and a familiar chat or run path in the application's offline test mode. Confirm that registration, approved tools and profile isolation behave as expected. Ordinary chat and run success values remain strings unless a structured result was requested.
4. Check the negotiated flags before exposing new commands. Handle missing flags as unsupported, missing model metadata as unknown and provider refusals as final for that attempt. Never silently substitute a different model, provider or paid operation.
5. For persistent sessions record the session ID, a unique turn ID and the expected revision before sending. On restart inspect the turn, reconcile uncertain actions with their destination and resume only on explicit instruction. Keep configuration, tenant identity and approval policy consistent. See [recovery](AGENT-SESSIONS.md).
6. Exercise the actual application's permission UI with a harmless operation. Verify a refusal, a changed destination, a lost tool reply and an account or profile change. [Host responsibilities](INTEGRATION.md) apply even to a trusted local tool.

### Downgrade limits

The rehearsal covers an encrypted profile, notes, a saved chat and an interrupted 0.8.1 run. Session records use a separate namespace. The old client cannot inspect, resume or delete a new session. Resolve pending external actions before switching versions. Use the newer client to manage its records. Preserve the whole profile and its OS-protected key. Restoring an old directory may also restore a stale journal. The test does not establish arbitrary downgrade support, cross-device portability, provider availability or recovery after key loss.

## Protocol 1 matrix

| Client | Bundled or test Core | Contract |
| --- | --- | --- |
| 0.8.1 | 0.8.1 | Existing chat, runs, team controls, optional MCP and memory according to build flags. |
| 0.8.1 | 1.0 candidate | Existing requests and results stay usable. Additive capability keys require no opt-in. The older SDK has no new methods. |
| 1.0 candidate | 0.8.1 | Existing operations remain available. Missing flags produce `unsupported_activity`, `unsupported_vision`, `unsupported_web_search` or `unsupported_agent_sessions` locally. |
| 1.0 candidate | 1.0 candidate | Negotiate `vision`, `webSearch` and `agentSessions` separately. New structured events are opt-in. Account and model restrictions remain independent. |
| Any | Incompatible protocol number | Fail initialization. Never guess a wire format or replay an operation to probe support. |

The supported SDK surfaces are Python, JavaScript with TypeScript declarations, and .NET 8. The [compatibility runner](../scripts/compat/README.md) exercises the installed archive contents, including an unchanged compiled C# consumer with both assemblies. The .NET package version advances independently of its retained `0.8.0.0` assembly binding during the candidate transition. The package ID contains the target RID. The namespace stays `AgentPort`.

## Candidate API freeze

The proposed 1.x surface consists of documented SDK methods, public argument types, result fields, error codes, capability flags and [protocol 1](PROTOCOL.md) methods and events. It includes the [extension contracts](CAPABILITIES.md), the existing run and team controls and the approval callback. Changes after the candidate require review, an entry in the [changelog](../CHANGELOG.md) and new verification of affected consumers. A revised candidate gets a new number and signed manifest.

| Operation | Python | JavaScript / TypeScript | C# |
| --- | --- | --- | --- |
| Check Core readiness | `get_activity` | `getActivity` | `GetActivityAsync` |
| Inspect one image | `inspect_image` | `inspectImage` | `InspectImageAsync` |
| Request hosted search | `search_web` | `searchWeb` | `SearchWebAsync` |
| Create a session | `create_agent_session` | `createAgentSession` | `CreateAgentSessionAsync` |
| Submit a turn | `send_agent_turn` | `sendAgentTurn` | `SendAgentTurnAsync` |
| Inspect a receipt | `get_agent_turn` | `getAgentTurn` | `GetAgentTurnAsync` |
| Continue explicitly | `resume_agent_turn` | `resumeAgentTurn` | `ResumeAgentTurnAsync` |

## 1.x compatibility and deprecation policy

These commitments apply from a stable 1.0 release.

- Preserve documented calls, defaults, required fields and meanings within 1.x. Maintain source compatibility across all clients and test the public .NET assembly against previously compiled consumers. Introduce optional extensions through capabilities. Keep old calls usable when a new capability is absent.
- Treat extra response fields as additive. Ignore unfamiliar optional metadata. Fail closed on unknown permissions, malformed receipts, unsupported mandatory options and unexpected executable tool requests. Continue to reject unknown request parameters where specified.
- Deprecate a public API in documentation and release notes before removal. Identify a replacement and a migration example in each affected SDK. Retain the old contract for the remainder of 1.x. Reserve incompatible removal or redefinition for a new major version. An incompatible wire format also requires a newly negotiated protocol.
- Keep existing protected records readable on supported forward upgrades or provide a reviewed migration and recovery path before shipping. Never silently discard an unreadable record or turn a missing acknowledgement into a new dispatch.
- The provider's model catalog, service availability, plan limits and externally imposed denials can change separately. Internal modules, test hooks, raw storage formats, generated prose, provider metadata, timings and exact token estimates are outside the public API guarantee. Security fixes may reject unsafe input. Document resulting behavior and remediation in the release notes.

## Reproduce the offline matrix

For these development tests use the current trusted scripts, which disable .NET first-use changes in temporary homes. The original `v1.0.0-rc.1` compatibility runner discards inherited .NET settings and can leave a temporary directory on the user's Windows `PATH`. To verify the signed release itself, follow the [tagged checkout procedure](RC-TESTING.md#verify-the-published-candidate).

Run from a trusted source checkout after building all three local SDKs. Supply the original signed 0.8.1 fixture directory containing `proofs/` and `packages/`. The [storage rehearsal](CAPABILITIES.md#upgrade-rehearsal) also requires the 0.8.1 source revision in local Git history and cached dependencies for both lockfiles.

```sh
python scripts/check_upgrade.py
python scripts/check_compat.py out/signed-v0.8.1 --sdk out/local
python sdks/verify_install.py --local --agent --runtime-stress out/local
```

For a fresh fixture download, run `python scripts/check_previous.py` instead of `check_compat.py` after building all three local SDKs. It downloads only the public 0.8.1 signature, manifest, checksums and three host packages into temporary storage. The offline verifier authenticates them against the fixed manifest digest, source commit and project public key before starting consumers. The test baseline stays on 0.8.1 when stable download links move.

Keep per-platform evidence for the exact build under test. The tests use random profiles and synthetic data. Owner-operated [account checks](LIVE-CHECKS.md) are separate.
