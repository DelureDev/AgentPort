> **Archived 0.1 regression fixture.** These historical instructions do not apply to the current release. Start with the [current integration guide](https://github.com/DelureDev/AgentPort/blob/main/docs/GUIDE.md) and [security policy](https://github.com/DelureDev/AgentPort/blob/main/SECURITY.md).

# AgentPort

A TypeScript library for local Node.js apps that use **Sign in with ChatGPT**. Let a user connect their own account, select an available model, stream a conversation, or run a small set of typed tools. Requests go from the user's runtime to OpenAI. No AgentPort server or developer API key is involved.

[MIT](LICENSE) · Node.js 24.15+ (24.x) · ESM · TypeScript declarations · Optional Electron adapter

[Integration guide](GUIDE.md) · [FAQ](FAQ.md) · [Security](SECURITY.md) · [Verification](https://github.com/DelureDev/AgentPort/blob/v0.1.0/VERIFICATION.md) · [Release guide](https://github.com/DelureDev/AgentPort/blob/v0.1.0/RELEASE.md)

## Can this steal my ChatGPT account?

AgentPort opens sign-in in your browser. **Never paste a password, one-time code, callback link, cookie or token into an app.** Check that sign-in starts at `https://auth.openai.com` and that the name and permissions match the app you chose.

The app you connect receives sensitive OAuth credentials. With permission it can make model requests against your plan, and a refresh token can extend access. The connector has no developer-operated relay or telemetry. A malicious host application, storage adapter or modified build could still copy credentials. Only authorize software you trust. [Review the trust boundaries and revocation steps.](SECURITY.md)

## What you can build

| Operation | Behavior |
| --- | --- |
| `signIn()` | Browser approval, loopback callback, PKCE, verified identity and granted scopes |
| `listModels()` | Visible models for the connected account in service order |
| `chat()` | Stream text and retain completed turns in memory until cleared |
| `registerTool()` and `run()` | Validate model calls against Zod schemas and return explicit handler results |
| `signOut()` | Attempt revocation, clear the session and retain local registration metadata |

The package has no desktop UI. The host supplies the browser handoff, private storage directory, consent UI and tools. Each host uses its own app name and registration. The [Electron adapter](https://github.com/DelureDev/AgentPort/blob/v0.1.0/src/electron.ts) adds operating-system credential protection when available and uses Chromium networking.

## Try it locally

The package is unpublished. From a reviewed checkout, with npm 11 and Node.js 24.15 or later in the 24.x line, run the following.

```sh
npm ci --ignore-scripts
npm run verify
npm run release:pack
```

Verification uses synthetic credentials and responses. The release command writes `agentport-connector-0.1.0.tgz` and `SHA256SUMS` after checking imports in an isolated Node and TypeScript consumer. It does not open a real sign-in or spend model usage. For a downloaded archive, compare its SHA-256 with the digest shown on the trusted GitHub release. Install the verified archive in your project by its local path.

```sh
npm install /path/to/agentport-connector-0.1.0.tgz
```

## Connect a local application

This example belongs in a trusted Node process. Pass the host's real app name, an existing private directory, and a function that opens a validated URL in the system browser. Call `signIn` only after the user chooses to connect. With no encryption adapter, only registration metadata persists. Tokens stay in memory.

```ts
import { Connector, profileStorage } from "@agentport/connector";

export function createClient(
  appName: string,
  directory: string,
  openBrowser: (url: string) => Promise<void>,
) {
  return new Connector({ appName, storage: profileStorage(directory), openBrowser });
}

export async function connect(client: Connector) {
  const session = await client.signIn();
  if (session.state !== "connected") return { session, models: [] };
  return { session, models: await client.listModels() };
}
```

When the user selects a model and submits a message, pass its `slug` to `client.chat({ model, text, onText })`. [The guide covers streaming, cancellation, safe tools and Electron.](GUIDE.md)

## Before connecting

- Check [plan eligibility and usage controls](https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites). A successful sign-in alone does not grant model access. Review [usage settings](https://chatgpt.com/settings/usage) before testing.
- Keep one connection per application, user and workspace. Never pool credentials or expose a general-purpose proxy. Review the [Sign in with ChatGPT Terms](https://openai.com/policies/sign-in-with-chatgpt-terms/).
- Read the [host responsibilities](https://github.com/DelureDev/AgentPort/blob/v0.1.0/INTEGRATION.md) before distributing an integration. Free access to the plan connection, user control and a clear privacy notice are essential.

## License and support

[MIT](LICENSE) © 2026 DelureDev. See [third-party notices](THIRD_PARTY_NOTICES.md) for runtime dependencies. AgentPort is independently developed and has no affiliation with or endorsement from OpenAI. The license covers this code. Access to OpenAI services is governed separately.

[Report a bug](https://github.com/DelureDev/AgentPort/issues/new/choose) with synthetic data. [Report security issues privately](SECURITY.md#report-a-security-issue).
