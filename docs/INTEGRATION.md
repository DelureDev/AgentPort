# Host responsibilities

This engineering review covers the local connector in version 0.3.1 Public Beta. The review was refreshed on December 21, 2026. It uses the [open-source integration documentation](https://developers.openai.com/siwc/token-sharing-open-source), the [Sign in with ChatGPT Terms](https://openai.com/policies/sign-in-with-chatgpt-terms/) effective November 4, 2026, and the [usage policies](https://openai.com/policies/usage-policies/). Review the current rules and the complete host app before distribution. This review provides no legal certification or approval from OpenAI.

## Which integrations fit?

A user installs a local app they control, reviews what it will send, connects their own ChatGPT account and uses their plan for that app's features. The app can stream answers and offer specific local functions. Each SDK starts the local Rust core as a child process with private pipes. It exposes no hosted API, general-purpose relay or shared key store.

Use each grant solely for the app the user connected. Do not expose a general API for other apps. Do not use the connector to serve other users from one subscription, rotate accounts around limits, resell access or forward unrelated workloads. Do not put plan use behind an app fee or paid upgrade. Keep tokens local and under the user's control. Do not place a persistent store on a hosted backend, in a synchronized folder or in a managed secret service.

## Review each release of your host

| Area | Connector behavior | Host responsibilities |
| --- | --- | --- |
| Identity | Own app name for initial registration, browser OAuth, S256 PKCE, verified identity and a local loopback response | Use an accurate name and authorized branding. Follow the [sign-in guidance](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) including **Continue with ChatGPT**. Never collect passwords or cookies. |
| Account choice | Each connector has one active registration. It checks the issued client ID and verified subject on return. It omits email and ID token hints to keep them out of browser URLs. The user may see the account selector again. | Offer distinct account and workspace labels, show the active account and allow new registrations. Use separate private profiles, even for identical email addresses. Reuse an existing registration on return. See [accounts and sessions](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions). |
| Permissions | Requests `openid profile email offline_access resource.invoke chatgpt.tokens.use.direct`. Requires the actual plan grant for model calls. | Explain identity, ongoing access, plan usage and applicable charges before connecting. Respect identity-only grants and refusals. Make cancellation and disconnection easy. |
| Data | The browser and local process communicate with OpenAI. Inference sends the user's input, instructions, prior turns and relevant tool schemas, arguments and results. The library uses `store: false`. | Publish an adequate privacy notice before processing personal data. Minimize data, obtain consent, disclose recipients and retention, and give users appropriate controls. Never send personal data of children under 13 or the applicable age of digital consent. |
| MCP | Optional client-side tools over stdio or Streamable HTTP. The core performs discovery before approval. Direct calls can run without a ChatGPT session. | Review each executable and endpoint. Disclose service recipients, arguments and tool results. Never give a server a ChatGPT token. Confirm consequential actions and enforce your own access controls. |
| Notes | Optional encrypted values scoped to the app profile. Only explicitly selected keys are included in model input. Sign-out clears saved notes. | Obtain consent to save and transmit data. Offer review and deletion. Explain that answers and tool calls can repeat selected information. |
| Request authority | Calls begin through host code. A tool run allows four model requests by default, up to 21 per explicitly authorized [agent segment](AGENT-RUNS.md). No built-in background jobs or telemetry. | Restrict actions to the connected user's activity. Require express consent for automation. Treat model output as untrusted. Obtain separate approval for consequential tool actions and show [usage controls](https://chatgpt.com/settings/usage). |
| Storage and recovery | Encrypted sessions with an OS-held key, memory fallback for new profiles, refresh recovery, revocation attempt and local sign-out. | Protect the process, files, IPC, logs and network adapters. Show warnings. Stop using a failed profile and explain how to disconnect in ChatGPT settings. Follow the [security guide](../SECURITY.md). |
| Operations | The MIT license covers AgentPort code. Third-party dependencies retain their respective licenses. | Provide user support, maintain the app and comply with applicable terms, licenses and law. Respect workspace, regional and plan limits. Do not alter or sublicense OpenAI technology or imply endorsement. Promptly report relevant incidents to OpenAI. |

## Example disclosure for a local host

Adapt this text to your implementation, data retention and support channel. Link to your full privacy notice before asking for consent.

> This app opens OpenAI in your browser. If you connect, it receives your account identifier, profile information, email when available and permission to stay connected. If you allow plan usage, it can send your messages, earlier turns and approved tool data to OpenAI. Requests use your ChatGPT allowance and may spend extra credits if you enabled them. Review [usage settings](https://chatgpt.com/settings/usage). You can cancel, sign out here or disconnect the app in ChatGPT settings. Never paste passwords or verification codes into the app.

If the host offers integrations, name each server and explain which data it will receive before configuring it. Give users a way to remove servers and review individual calls. Show selected notes before sending them. See the [MCP guide](MCP.md).

Tell users whether your host protects credentials with the operating system or keeps them in memory. Explain any additional destinations, logging, deletion schedule, support contact and data rights. Keep the core inside the local application boundary. Never relay arbitrary protocol frames from an untrusted process. Review host packaging, update mechanisms, tool handlers and logging before connecting.
