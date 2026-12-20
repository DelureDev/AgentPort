# Verification report

AgentPort 0.1.0 was checked locally on Windows 11 x64 with Node.js 24.15.0, npm 11.12.1 and TypeScript 5.9.3. All automated authentication and model responses are synthetic. Test runs use disposable directories.

## Reproduce the checks

```sh
npm ci --ignore-scripts
npm run verify
npm audit --audit-level=moderate
npm audit signatures
```

On Windows, add the following checks. Packaging writes the tested archive and its checksum to the checkout root.

```sh
npm --prefix tests/electron ci
npm run test:electron
npm --prefix tests/electron audit --audit-level=moderate
npm --prefix tests/electron audit signatures
npm run release:pack
npm run verify:live -- --simulate
```

## Local evidence

| Check | Result | Evidence |
| --- | --- | --- |
| Clean install, type checking and build | PASS | ESM JavaScript and declarations for five modules. Electron stays outside the core dependency tree. |
| Node suite | PASS | 73 passed with no failures or skips. Coverage includes OAuth, loopback, signed test identities, rotation, streaming, bounded tools, cancellation, limits and storage. |
| Packed consumer | PASS | 17 allowlisted files. Checked MIT and notices against all four installed runtime packages, installed the archive in isolation, compiled documentation examples and ran the NodeNext consumer. Both public imports work without Electron installed. Internal subpaths are closed to normal package imports. |
| Electron 45.8.2 | PASS | Exercised Windows OS protection, isolated memory-only networking, browser URL checks, cookies, headers, form encoding, redirect refusal, SSE, a regional refusal and cancellation against a loopback service. |
| Synthetic release check | PASS | The packaged connector completed three separate Electron processes. Verified protected restart, catalog, two turns, one bounded tool, cancellation, simulated revocation, signed-out restart and local refusal. |
| Dependency audit | PASS | No known vulnerabilities reported for either lockfile at review time. Registry signatures verified for 11 core and development packages and 15 Electron test packages, with eight verified attestations in each installation. |

## Independent review

Two read-only `routing_reviewer` agents were requested with `gpt-6.1-sol` at high effort. The runtime confirmed role selection. The model and effort are recorded as requested, with no fallback reported. The lead implemented fixes and reran the checks. The reviews covered credential lifecycle and distribution safety separately. They do not constitute an external security audit.

| Finding | Resolution and regression evidence |
| --- | --- |
| Unrelated callback traffic could consume a sign-in attempt | Validate state before claiming the callback. Test unrelated and duplicate traffic with a real loopback listener. |
| Concurrent sign-out could revoke an old refresh token | Wait for the exchange, revoke the newest known replacement once and clear the session. Test four race points. |
| Storage or key-service failures after rotation could lead to spent-token reuse | Retire the durable predecessor before submission. Hold the replacement separately until verified and saved. Test recovery, expiry, altered identity and failed writes. |
| A lost or malformed success could leave the predecessor eligible for retry | Require a fresh sign-in and report uncertainty about remote revocation. Test both outcomes and a separate explicit temporary refusal. |
| Packaging and privacy disclosures needed verification | Check the package allowlist and dependency notices. Exclude test hosts and fixtures. Keep real sign-in separate and require consent before every model request. |

The focused rotation suite passed all 13 cases on re-review. Packaging and consent handling passed the second read-only review.

## Candidate-specific evidence

Use the [workflow history](https://github.com/DelureDev/AgentPort/actions/workflows/verify.yml) for the exact tagged commit and the [release assets](https://github.com/DelureDev/AgentPort/releases) for checksums. The [release guide](RELEASE.md) covers ref scanning, asset verification, owner acceptance and settings that depend on visibility. A passing run on a different commit provides no acceptance evidence for a new build.

**Not run in automation** — real sign-in, model use, service-side revocation, account-specific limits or billing. The owner-operated check verifies the provider's revocation acknowledgment and local disconnection. It does not independently replay a revoked token. Live results from an earlier build cannot establish these properties for this package.
