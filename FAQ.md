# Frequently asked questions

[Overview](README.md) · [Guide](GUIDE.md) · [Security](SECURITY.md)

## Will you steal my account?

The project has no account collection service. The browser handles your OpenAI login. AgentPort never asks you to paste a password, one-time code, cookie, session token or callback URL. The standard SDK has no method to export tokens.

Approval gives the **local application** useful authority. It can ask OpenAI to use your plan and can send data it has access to. The core can refresh this access. A malicious program running under your OS account could misuse it. Verify the app, publisher, account, requested permissions and source of the binary before granting access. [Review the security model](SECURITY.md).

## What leaves my computer?

The browser and core communicate with OpenAI. Sign-in exchanges an app name, local installation identifier, permissions and OAuth material. The app can receive session status and an email address. Inference sends model choice, instructions, messages, prior turns or task context and relevant tool definitions and results. The core does not upload documents automatically. A handler you or the host wrote can send file data. Read the host's privacy notice.

## Do I need Node.js for my Python or C# project?

No. Python starts a binary included in its wheel. NuGet supplies a native executable for your platform. TypeScript and JavaScript share one Node.js ESM package. A Rust compiler is only needed to build the native runtime from source. There are no package installation hooks that fetch an executable.

## Can I integrate another language?

Yes. Spawn the matching core with private stdin and stdout pipes. Follow [protocol 1](docs/PROTOCOL.md) and enforce the same consent and security rules. The first release includes three SDKs. There is no system service to install or port to configure.

## Which plan, workspace and model will work?

The authorization screen and the service decide availability. A paid plan alone cannot guarantee access. License, account, region, individual app settings and workspace policy can each affect the result. A workspace administrator may need to approve plan use by open-source software. Respect that decision. Do not copy credentials between workspaces or try to route around restrictions.

After sign-in, call `listModels` or the corresponding method in your language. Offer returned names in their original order and send the chosen slug. There is no hardcoded model entitlement. [OpenAI's integration documentation](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) describes the model catalog and supported calls.

## Can this cost money?

Requests use the connected user's allowance. Extra credits may be consumed if enabled. A single tool task can make up to four model calls. Check [usage settings](https://chatgpt.com/settings/usage) before authorizing a test. Cancellation cannot reverse usage already incurred.

## Does the app remember conversations?

A client keeps completed chat turns in process memory until you clear them, sign out, switch sessions or close it. A tool task has separate context. AgentPort requests `store: false`. Host logging, browser history and OpenAI's own retention rules are separate. No claim of zero retention is implied.

## How do I disconnect?

Use the host's sign-out button. When the application is unavailable or remote revocation is uncertain, disconnect it in ChatGPT settings. Closing the window alone can leave a protected session ready for next time. See [recovery instructions](SECURITY.md#disconnect-and-recover).

## Troubleshooting

| Symptom or safe code | Action |
| --- | --- |
| Browser says to return, app still disconnected | The redirect arrived. Wait for the local exchange and identity verification. Read the app's final state. Never copy the URL into support chat. |
| `access_denied`, `workspace_denied`, `forbidden` | Review consent and account selection. For a managed workspace, contact its administrator. |
| `unsupported_region` | The service refused the request for this region. Consult OpenAI support if it appears incorrect. |
| `signed-in-no-plan`, `plan_required` | Identity succeeded without a usable plan grant. Check eligibility and request consent only when the user asks. |
| `reauth-required`, `reauth_required`, `unauthorized` | Reconnect in the browser. Do not replay old tokens. |
| `invalid_client`, `invalid_identity` | Check installation integrity and system time. Start a fresh profile if the registration is no longer valid. |
| `profile_locked`, `busy` | Close the other owner of this profile or wait for the in-flight call. |
| `storage` or a persistence warning | Unlock the OS vault. A new profile can run in memory. An unreadable protected session fails closed. |
| `limit` | Stop requests and review usage. After recovery, explicitly resume. |
| `temporary`, `timeout`, `network`, `interrupted` | Check connectivity and proxy policy. Review any side effects before a manual retry. |
| `sensitive_input` | Remove credentials from prompts, instructions, tool metadata or outputs. |
| `arguments`, `invalid_params`, `tool_failed`, `budget` | Check schemas, timeouts, JSON values, handler approvals and [execution limits](docs/PROTOCOL.md). |
| `core_unavailable` | Check the package digest, target architecture, executable permissions and endpoint security policy. Reinstall a trusted package. |

For a support report include only the release version, platform, SDK, safe code and synthetic reproduction steps. [Report security issues privately](SECURITY.md#report-a-security-issue).
