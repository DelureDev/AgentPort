# AgentPort 0.1.0

First release of the standalone TypeScript connector for user-controlled Node.js applications.

- Connect through a system browser with PKCE and a local callback. Keep each account registration separate.
- List eligible models, stream conversations and cancel requests. Register typed local tools with input validation and execution limits.
- Use memory-only credentials by default or opt into the Electron main-process adapter with protected storage and isolated networking.
- Recover from interrupted token rotation, reject unrelated callbacks and surface uncertainty when revocation cannot be confirmed.

## Installation

Use Node.js 24.15+ within the 24.x line and npm 11. Compare the attached package digest with `SHA256SUMS` and the trusted GitHub release digest before installing.

```sh
npm install ./agentport-connector-0.1.0.tgz
```

The archive contains ESM, TypeScript declarations, documentation and license notices. npm resolves the four pinned runtime dependencies. The Electron adapter uses Electron supplied by your host. No npm registry publication is required.

## Limits

Service availability depends on your account, workspace, plan and location. Usage can consume plan allowance or extra credits. The host supplies consent, account selection and tool authorization. The Electron adapter has been exercised on Windows. The connector has no cross-process profile lock.

Read the [guide](https://github.com/DelureDev/AgentPort/blob/v0.1.0/GUIDE.md), [trust boundaries](https://github.com/DelureDev/AgentPort/blob/v0.1.0/SECURITY.md) and [verification report](https://github.com/DelureDev/AgentPort/blob/v0.1.0/VERIFICATION.md). Licensed under MIT. This independent project is unaffiliated with OpenAI.
