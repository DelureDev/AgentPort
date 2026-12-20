> **Archived 0.1 regression fixture.** These historical instructions do not apply to the current release. Start with the [current integration guide](https://github.com/DelureDev/AgentPort/blob/main/docs/GUIDE.md) and [security policy](https://github.com/DelureDev/AgentPort/blob/main/SECURITY.md).

# Integration guide

[Overview](README.md) · [FAQ](FAQ.md) · [Security](SECURITY.md)

## Create one connection per profile

Use Node.js 24.15+ in the 24.x line and ESM. The package includes TypeScript declarations. TypeScript hosts should provide the matching `@types/node`. The [README](README.md#try-it-locally) covers building and installing the archive.

Create a `Connector` in a trusted process. Reuse it across requests for one app, one user and one workspace. Protect the profile directory with user-only permissions. Never share a profile across running processes. Serialize sign-in, model requests and sign-out. The connector does not provide an interprocess lock.

```ts
import { mkdir } from "node:fs/promises";
import { Connector, profileStorage } from "@agentport/connector";

export async function createLocalClient(
  appName: string,
  privateDir: string,
  launchInSystemBrowser: (url: string) => Promise<void>,
) {
  await mkdir(privateDir, { recursive: true, mode: 0o700 });
  return new Connector({
    appName,
    storage: profileStorage(privateDir),
    async openBrowser(url) {
      const target = new URL(url);
      if (target.origin !== "https://auth.openai.com" ||
          target.pathname !== "/api/accounts/authorize" ||
          target.username || target.password || target.hash) {
        throw new Error("Unexpected sign-in URL");
      }
      await launchInSystemBrowser(target.href);
    },
  });
}
```

Use the host's platform URL-opening API. Never interpolate a URL into a shell command, print it, or send it to a renderer. The default Node transport uses the runtime's `fetch`. If a custom transport is required, it receives sensitive request bodies and headers. Use only a trusted implementation that preserves HTTPS verification, rejects redirects, supports cancellation and streams response bodies.

## Sign in and select a model

Explain the personal data, plan permissions, storage and usage charges before the user connects. Provide a clear way to cancel. A request to sign in opens the user's browser and temporarily listens on IPv4 loopback for up to three minutes by default. Never ask the user to paste a callback.

```ts
import type { Connector } from "@agentport/connector";

export async function signIn(client: Connector, signal: AbortSignal) {
  const session = await client.signIn(signal);
  if (session.state !== "connected") return { session, models: [] };
  const models = await client.listModels(signal);
  return { session, models };
}
```

Use a separate profile when switching accounts. On startup read `await client.getSession()` without automatically opening the browser. Display `session.warning` if present. Recovery may need a request for signing keys to finish verifying a pending token rotation. If the outcome is uncertain, check [refresh and recovery](SECURITY.md#refresh-and-recovery). Model requests require the granted `chatgpt.tokens.use.direct` scope. The model catalog and allowed capabilities may vary. Let the user select an entry and send its `slug`.

| Session state | Host action |
| --- | --- |
| `signed-out` | Offer sign-in |
| `signed-in-no-plan` | Explain that model access is disabled. Offer another consent request through `signIn()` on user action |
| `connected` | Load the catalog, handle refresh or authorization errors, and enable user-initiated requests |
| `reauth-required` | Explain the expired or revoked session and offer a fresh sign-in |

## Stream a conversation

```ts
import type { Connector } from "@agentport/connector";

export function ask(
  client: Connector,
  model: string,
  text: string,
  signal: AbortSignal,
  renderText: (chunk: string) => void,
) {
  return client.chat({ model, text, signal, onText: renderText });
}
```

The promise resolves to the complete answer. Avoid appending it to an already rendered stream. Treat every fragment as untrusted text. Render it as plain text or sanitize any markup. Abort the signal to stop. Only completed turns enter local history. `client.clear()` resets it while idle. Prior turns are resent on later messages, so clear history at privacy boundaries and before a conversation grows too large.

## Add a read-only tool

Install a matching Zod 4 version in your host if you use schemas directly. This example exposes one bounded calculation. The model can ask for it only during `run()`. Register tools once, before running a request.

```ts
import { z } from "zod";
import type { Connector } from "@agentport/connector";

export function registerConversion(client: Connector) {
  client.registerTool(
    "minutes_to_seconds",
    "Convert a duration from whole minutes to seconds.",
    z.strictObject({ minutes: z.number().int().min(0).max(1440) }),
    ({ minutes }) => ({ seconds: minutes * 60 }),
  );
}

export function convert(client: Connector, model: string, signal: AbortSignal) {
  return client.run({
    model, text: "Use the conversion tool to convert 12 minutes to seconds.",
    signal,
    onTool({ name, phase }) { console.info(name, phase); },
  });
}
```

`run()` starts with fresh context. It may make up to four model requests and accepts up to 16 tool calls in total. Serialized tool results have a combined 1 MiB budget. Each model stream is limited to 8 MiB. A handler receives validated arguments and `{ round, signal }`. Return JSON-serializable, non-sensitive data. Treat model output as untrusted. Authorize every action inside the handler, enforce resource boundaries, and require separate human approval before making changes. Cancelling an operation cannot undo a running handler's side effects.

## Use Electron when appropriate

The optional adapter runs in the main process. It takes the host's Electron objects and does not install Electron in Node consumers. It was tested with Electron 45 on Windows. Set up a private profile directory and a single-instance lock before opening the connector. Keep Node integration disabled in the renderer and expose only a narrow, validated IPC interface.

```ts
import { app, safeStorage, session, shell } from "electron";
import { join } from "node:path";
import { Connector } from "@agentport/connector";
import { electronOptions } from "@agentport/connector/electron";

await app.whenReady();
const options = await electronOptions(
  { safeStorage, session, shell },
  app.getName(),
  join(app.getPath("userData"), "agentport"),
);
const client = new Connector(options);
```

The adapter creates a separate in-memory network session, omits cookies and uses system network policy. It keeps tokens in memory when protected storage is unavailable. See the [storage and network boundaries](SECURITY.md).

## Handle errors and disconnect

Catch `AuthError` and `ConnectorError`. Branch on `error.code` and use the numeric `status` when present. Do not log full exceptions, authentication URLs, service bodies or credentials. Default deadlines are 30 seconds for the catalog and 120 seconds for a turn. A turn accepts `timeoutMs`.

| Error code | Action |
| --- | --- |
| `plan_required`, `reauth_required`, `unauthorized` | Recheck the session and let the user reconnect |
| `forbidden` | Check account, region and workspace policy |
| `limit` | Pause. Show [usage settings](https://chatgpt.com/settings/usage). Call `client.resumeAfterLimit()` only when the user is ready to try again |
| `sensitive_input` | Remove secrets from prompts, instructions or tool data |
| `arguments`, `unknown_tool`, `duplicate`, `budget`, `tool_output` | Stop the operation and review the tool contract |
| `cancelled`, `timeout`, `interrupted`, `incomplete` | Discard incomplete output. Do not replay actions automatically |

Use `await client.signOut()` to attempt revocation and clear the local session. Display any warning. Registration metadata is retained for the same account. If storage fails, stop using that profile until it is repaired. Disconnect the integration in ChatGPT settings if remote revocation was not confirmed.
