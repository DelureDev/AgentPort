# Frequently asked questions

[Overview](../README.md) · [Guide](GUIDE.md) · [Security](../SECURITY.md)

**New to AgentPort?** [Build with AI](BUILD-WITH-AI.md) · [Try it without signing in](QUICKSTART.md) · [Check account access](#is-my-chatgpt-account-safe) · [Remove the example](QUICKSTART.md#remove-the-example)

If an AI helped you build the app, check what it runs and sends before connecting your account.

## Why does a new method report unsupported?

The development SDK needs the corresponding [Core capability](CAPABILITIES.md). An old Core cannot perform these requests. A supported local method may still be denied by the account or unavailable on the selected model. Keep the requested constraints intact and present the error. Never retry by silently changing providers, model or search restrictions.

## Does AgentPort run in the background?

The SDK starts a local native child process when used. It is not a system service and does not install a startup task. Closing the SDK client ends its process, but closing a window may leave the host app running. A saved sign-in can remain for next time. Background model use requires your express consent under [OpenAI's terms](https://openai.com/policies/sign-in-with-chatgpt-terms/).

## What gets installed on my computer?

The SDK package contains a language library and a native executable for your platform. Protected sign-in data lives in an AgentPort profile under your OS local data directory, with its key in the OS credential vault. Optional saved notes use that profile too. Your app, language runtime and added tools have their own files and permissions.

## Can it read my files?

AgentPort does not automatically scan or upload your documents. The host app and local tools can read files allowed by your OS account and can send their contents in requests. AgentPort is not a sandbox. Review file handlers and tool permissions, especially in AI-generated code, and send only the data you intend.

## Can developers see my conversations?

AgentPort has no developer account server or telemetry endpoint. Requests go to OpenAI, and the host app receives your prompts and replies. That app can save or transmit them through its own logging, analytics or services. Read its privacy notice and inspect its code before trusting it with private data. Open-source code alone does not establish what a downloaded app runs.

## Will this read or appear in my ChatGPT history?

AgentPort does not import your ChatGPT conversations. It maintains its own conversation context and sends model requests with `store: false`. This is not a ChatGPT history sync feature or a promise of zero retention. The host app's storage and OpenAI's retention rules are separate. See [conversation storage](#does-the-app-remember-conversations).

## Is my ChatGPT account safe?

**Sign in only at `auth.openai.com` in your browser.** AgentPort has no account collection service. The browser handles your OpenAI login. AgentPort never asks you to paste a password, one-time code, cookie, session token or callback URL. The standard SDK has no method to export tokens.

Approval gives the **local application** useful authority. It can ask OpenAI to use your plan and can send data it has access to. The core can refresh this access. A malicious program running under your OS account could misuse it. Verify the app, publisher, account, requested permissions and source of the binary before granting access. Check the app name in your browser. Sign out in the app or [disconnect it](#how-do-i-disconnect) in ChatGPT settings. [Review the security model](../SECURITY.md).

## I have ChatGPT Plus. What should I expect?

The maintainer used a personal Plus account on Windows with the Python SDK and confirmed a streamed conversation and a local tool call. That test used a 0.3.1 build. The release report records the 0.6.0 check separately. [See the test scope](VERIFICATION.md#historical-060-results) and [the plan table](../README.md#will-my-plan-work). Your workspace and region can affect approval.

The app requests identity, email, ongoing access and permission to use your plan. Only proceed if the app and data preview match what you expect. Requests consume allowance and can spend [extra credits](https://chatgpt.com/settings/usage) if enabled. An app can stay connected after you close it.

## What leaves my computer?

The browser and core communicate with OpenAI. Sign-in exchanges an app name, local installation identifier, permissions and OAuth material. The app can receive session status and an email address. Inference sends model choice, instructions, messages, prior turns or task context and relevant tool definitions and results. The core does not upload documents automatically. A handler you or the host wrote can send file data. Read the host's privacy notice.

If the app enables MCP, it also contacts the configured servers for discovery and sends approved tool arguments to them. Tool descriptions can reach OpenAI before a tool runs. Direct calls skip inference. The [data flow table](MCP.md) covers each operation.

## Is AgentPort an MCP server?

AgentPort is a client. It lets your app discover and use tools from servers you trust. For example, your app can ask a local inventory server how many pencils are in stock. It can show the answer directly or let ChatGPT use it in a reply. AgentPort does not expose a subscription or a general network listener to other apps.

## Can an MCP server get my ChatGPT token?

AgentPort gives the server no method to request it. Remote services can use a separate credential. Local servers start with a restricted environment. **A local executable can still access resources allowed to your OS account.** Check the server before configuration, which starts it even if you later decline every tool. Approving a call controls one action. It cannot sandbox a process.

## Can I try tools without signing in?

Yes. [Start with the interactive Python demo](QUICKSTART.md). You can decline a lookup, approve just one and close the connection without an account.

For an automated test, [run the offline MCP check](../examples/README.md#automated-check) with the verified prebuilt wheel. Alternatively, [build the Python SDK](LOCAL-BUILD.md) and run `python scripts/check_live.py --offline --packages out/local`. If you have the verified release files under `out/packages`, omit `--packages out/local`. It checks refusal and approval against a read-only sample server. It sends no request to a model. Other external services may have their own fees and access requirements.

## Which package can I trust?

Use a reviewed source build or [verify a signed release](SIGNING.md). The download helper automatically checks the approved digest and project signature. These checks confirm the expected release bytes. Deciding whether to trust the publisher and app is a separate step. Check the public key independently. The project has not released any packages through a registry. A matching name does not establish who built the package. Local builds are unsigned. A detached project signature does not provide an OS publisher certificate.

## Do I need Node.js for my Python or C# project?

The SDK itself does not need Node. The optional download helper and signature verifier use Node.js 22+. The [Python walkthrough](../examples/first-chat.md#python) uses pip with pinned hashes. You can also [verify a download with OpenSSL](SIGNING.md#independent-verification-with-openssl).

Python starts a binary included in its wheel. NuGet supplies a native executable for your platform. TypeScript and JavaScript share one Node.js ESM package. A Rust compiler is only needed to build the native runtime from source. There are no package installation hooks that fetch an executable.

## Can I integrate another language?

Yes. Spawn the matching core with private stdin and stdout pipes. Follow [protocol 1](PROTOCOL.md) and enforce the same consent and security rules. The current release includes three SDKs. There is no system service to install or port to configure.

## Which plan, workspace and model will work?

The authorization screen and the service decide availability. A paid plan alone cannot guarantee access. License, account, region, individual app settings and workspace policy can each affect the result. A workspace administrator may need to approve plan use by open-source software. Respect that decision. Do not copy credentials between workspaces or try to route around restrictions.

After sign-in, call `listModels` or the corresponding method in your language. Offer returned names in their original order and send the chosen slug. There is no hardcoded model entitlement. [OpenAI's integration documentation](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) describes the model catalog and supported calls.

## Can this cost money?

Requests use the connected user's allowance. Extra credits may be consumed if enabled. A tool task allows up to four coordinator requests by default. Each explicitly authorized [agent segment](AGENT-RUNS.md) can use up to 513, including the final response. Ultra can make additional specialist requests within the shared call limit of 16 by default and 512 at most. Check [usage settings](https://chatgpt.com/settings/usage) before authorizing a test. Cancellation cannot reverse usage already incurred.

## Does the app remember conversations?

A client keeps completed chat turns in process memory until you clear them, sign out, switch sessions or close it. Save a [named encrypted chat](USAGE.md#saved-chats) explicitly to reopen it later. Clear, close and sign-out leave saved copies intact. Delete those copies separately while connected. A tool task has separate context. AgentPort keeps a bounded in-memory run history. [Opt-in encrypted checkpoints](AGENT-RUNS.md#context-storage-and-cleanup) survive restart and sign-out. Use run deletion to remove them. AgentPort requests `store: false`. Host logging, browser history and OpenAI's own retention rules are separate. No claim of zero retention is implied.

An app can also opt into [encrypted notes](MCP.md#save-a-note-and-choose-when-to-use-it). It explicitly saves each item and chooses what to include with a request. Notes survive closing the client. `clear` affects chat history, `forget` removes one note and sign-out clears the profile's notes.

## How do I disconnect?

Use the host's sign-out button. When the application is unavailable or remote revocation is uncertain, disconnect it in ChatGPT settings. Closing the window alone can leave a protected session ready for next time. See [recovery instructions](../SECURITY.md#disconnect-and-recover).

## How do I remove AgentPort completely?

Sign out first and check any revocation warning. Disconnect the app in ChatGPT settings if remote revocation is uncertain. Neither deleting files nor uninstalling an SDK revokes access remotely. Sign-out removes the local grant and saved notes, but registration files and the protected key may remain.

Follow [Remove the example](QUICKSTART.md#remove-the-example) for the example's files and profile. For your own app, remove its SDK dependency and only the profile directory and vault entry you have identified as belonging to it. Do not delete the whole AgentPort data directory or unrelated vault entries when other apps use them. App logs, downloaded packages and copies already sent to services need separate handling.

## What happens if I cancel ChatGPT?

When your paid access ends, the app can use only the capabilities your remaining plan and workspace allow. A connected app may lose access to models or plan usage. The [offline example](QUICKSTART.md) still works. Cancelling does not clear local app data or revoke an app's connection. [Disconnect separately](#how-do-i-disconnect).

## Does disconnecting cancel my subscription?

No. Signing out, uninstalling AgentPort or disconnecting an app does not cancel your ChatGPT subscription. Manage cancellation with the provider that bills you, such as ChatGPT or your mobile app store. See [OpenAI's cancellation instructions](https://help.openai.com/en/articles/7232927-canceling-your-chatgpt-subscription). Changing billing settings does not reverse past usage.

## Can I build an app for friends?

Yes, subject to [OpenAI's Sign in with ChatGPT terms](https://openai.com/policies/sign-in-with-chatgpt-terms/). Each friend connects their own eligible account in their own local app installation. Do not distribute your profile, credentials or subscription access. One person's subscription must not serve another person's requests, and accounts must not be rotated to bypass limits. Present your app's real name, privacy notice and sign-out controls. Plan use through this connection must be available without charging users or requiring a paid app upgrade.

## Troubleshooting

| Symptom or safe code | Action |
| --- | --- |
| `STOP verified host wheel or SHA256SUMS unavailable` | Run `node scripts/get_sdk.mjs python` to retrieve both verified files. Alternatively, [build the wheel](LOCAL-BUILD.md) and use `--packages out/local` or put the matching [verified release files](SIGNING.md) in `out/packages`. |
| Checksum or signature mismatch | Stop. Do not install or sign in. Check your trusted checkout, key, platform and release version. Download a clean copy. |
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
| `arguments`, `invalid_params`, `tool_failed`, `budget` | Check schemas, timeouts, JSON values, handler approvals and [execution limits](PROTOCOL.md). |
| `permission_denied` | Inspect the tool policy and approval UI. A missing handler or any answer other than boolean true denies the call. |
| `mcp_disconnected`, `mcp_transport_error`, `mcp_http_error` | Check the outcome at the server first. Reconfigure to reconnect. Avoid automatic retries. |
| `mcp_protocol_error`, `mcp_remote_error`, `mcp_tool_error` | Check the [supported protocol](MCP-TRANSPORT.md), tool name and schema. Keep server response bodies private. |
| `mcp_token_unavailable`, `mcp_spawn_failed` | Check the dedicated service variable or trusted executable path. Restart the client after changing its environment. |
| `memory_disabled`, `memory_missing`, `memory_storage_unavailable` | Enable memory in the full configuration, check the key and unlock the local OS vault. |
| `feature_unavailable` | Select a core built with the requested feature. Release archives include both. |
| `core_unavailable` | Check the package digest, target architecture, executable permissions and endpoint security policy. Reinstall a trusted package. |

For a support report include only the release version, platform, SDK, safe code and synthetic reproduction steps. [Report security issues privately](../SECURITY.md#report-a-security-issue).
