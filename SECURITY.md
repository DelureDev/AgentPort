# Security and privacy

[Overview](README.md) · [Integration guide](docs/GUIDE.md) · [FAQ](docs/FAQ.md)

## Report a security issue

Never post vulnerabilities, exploit details, credentials or private data in public issues or pull requests.

1. Use [Report a vulnerability](https://github.com/DelureDev/AgentPort/security/advisories/new) for a private report to the maintainers. If that form is unavailable, check the [Security page](https://github.com/DelureDev/AgentPort/security). [GitHub describes how private reports work](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately).
2. If the button is unavailable, create an empty **private** GitHub repository with a neutral name such as `agentport-contact`. Invite only the maintainer [@DelureDev](https://github.com/DelureDev). Wait for acceptance, verify the account and repository visibility, then open a **private** issue there. Keep the invitation and repository description free of sensitive details. Do not send binaries or grant access to existing projects.
3. Include the affected version, operating system, impact, expected behavior and redacted steps using synthetic data. Never include a real profile, screenshot, callback URL or token. If you have already disclosed a credential, follow the recovery instructions below.

Reports should target the latest stable release or main. The initial report should contain only enough information to arrange a safe follow-up. There is no guaranteed response time. A host operator who discovers a SIWC vulnerability or breach affecting users should also promptly notify OpenAI in line with its [terms](https://openai.com/policies/sign-in-with-chatgpt-terms/).

## Trust boundaries

The user trusts the installed host app, the local Rust core, the browser, the OS account and their update channels. The SDK talks to one child process through private pipes. There is no AgentPort account server, developer key or telemetry endpoint. The only listener belongs to an active sign-in and binds an ephemeral IPv4 loopback port.

The core owns OAuth credentials. SDK methods never return a verifier, callback URL, ID token, access token or refresh token. A session can disclose the user's email address. Treat prompts, deltas, tool data and the profile identifier as sensitive. Never record pipe traffic, browser URLs, authorization headers, full service errors or private data in analytics and crash reports.

**A child process is not a security sandbox.** A hostile host can replace an executable, call methods on the user's behalf, access local resources or misuse results. App names and profiles separate registrations for cooperating applications. They do not authenticate a local caller. Other software running with the same OS privileges may be able to access files, the credential store, memory or browser data. Verify the app and distributor before authorizing it. Run under a dedicated OS account when stronger isolation is required.

## Authentication and storage

- Sign-in opens the system browser at `https://auth.openai.com`. The core uses per-attempt state, nonce and S256 PKCE, validates the callback host and path and checks signed identity claims. Browser completion is provisional until the token exchange and verification finish.
- The core sends credentials through its configured HTTPS calls to OpenAI. Automatic HTTP redirects are disabled. Trust the machine's certificate roots, proxy configuration and browser. Network inspection software on managed devices may see traffic. Model requests use `https://api.openai.com/v1`.
- A per-profile random key protects the AES-256-GCM record. The key is held by Windows Credential Manager, macOS Keychain or Linux Secret Service. The record lives under the OS local data directory at `AgentPort/oauth/<profile digest>/session.enc`. Do not copy, sync or share that directory. A file lock excludes concurrent owners.
- Fresh sessions can fall back to memory with a warning when the vault is unavailable. An existing protected record that cannot be opened fails closed. A storage failure can require sign-in again. Refresh rotation retires the old grant before sending a request. Pending replacements cannot authorize inference until verified.
- Notes are opt-in. The core stores them in the same encrypted profile. Writes fail if protected storage is unavailable. The host can read any note in its profile and can select notes to send to OpenAI. Never use notes as a password manager. Removing a note does not erase previously sent copies.
- Sign-out clears profile notes and removes the local grant before attempting revocation when a refresh token is available. The installation registration, account binding, protected key, directory and lock file may remain. Closing a client ends the process and clears in-memory conversation state. It preserves any saved grant.

See the [authentication implementation notes](docs/AUTH.md) and [host responsibilities](docs/INTEGRATION.md).

## Saved conversations

[Named chat snapshots](docs/USAGE.md#saved-chats) can contain private text, delegated results and encrypted reasoning items needed for replay. The application must obtain consent before saving them. They use a separate authenticated namespace under the profile’s OS-protected key. No plaintext fallback is available. Delete unwanted snapshots before disconnecting. Clearing the active chat or signing out does not delete saved copies. Restoring is local, and a later message may send restored context to the provider.

## Agent teams

Construct [team plans](docs/TEAMS.md) in trusted host code. Show the user which models participate and how many requests the plan adds. The original task goes to every member. Each later stage sees earlier findings. A member can quote private text in a finding. Exclude data that must stay with one participant. Only the coordinator receives selected profile notes. Members receive schemas for their own grants and their own tool results. The coordinator and later stages can see anything a member quotes in its report. Treat member reports as untrusted model output and enforce permissions in the host, including when a reviewer recommends an action.

Grant only exact host or MCP tool names. In a team with grants, check the optional `agent`, `callId`, endpoint, arguments and intended effect at every approval. No `agent` means the coordinator. Keep approval prompts independent of tool and model content. For a durable host tool, bind `toolIdentity` to the implementation and destination. Use server-side idempotency keys and verify uncertain outcomes against an independent receipt before resolving. Repeats with different arguments and new runs can still perform the same business action.

Team instructions, private tool histories and outputs are part of opt-in encrypted checkpoints. Full inspection exposes results. Avoid logging them or copying them into diagnostics. A missing specialist response can be charged again on explicit resume.

## Agent checkpoints

Persistent runs require explicit opt-in and an available profile key. The core authenticates each snapshot with AES-256-GCM and binds it to the installation, account and task ID. Data lives below `AgentPort/oauth/<profile digest>/runs/`. The process holds the profile lock during all operations. Snapshots can contain prompts, instructions, tool arguments, opaque provider state, results, approvals, operation IDs and answers. Treat every export, approval and recovery screen as sensitive. Progress excludes raw tool payloads, though public model text may repeat them.

The [retention policy](docs/AGENT-RUNS.md#context-storage-and-cleanup) keeps uncertain operations until explicit cleanup. Closing or signing out does not delete durable checkpoints. Delete them separately before sign-out if needed. A malicious local process, filesystem rollback or compromised host remains outside this boundary.

Never resume automatically after a timeout, lost response or process failure. A sent operation may have committed even if the caller sees an error. Reconcile against a trusted external status source and verify the exact target and operation before supplying a host-attested result. Never expose `resolveRun` to model-controlled tools. Revalidate external tenant and handler identity on restore. Changing a file behind a stable path can redirect an action without changing its advertised schema. See [recovery guidance](docs/AGENT-RUNS.md#reconcile-a-missing-result).

## MCP server trust

The MCP client is disabled until configured. Trust the server, its administrator, executable, dependencies, configuration and update path **before** discovery. Never let a model, tool result, webview or untrusted project specify commands, arguments, URLs, credential names or policy. Prefer a separate low-privilege OS account or sandbox when using third-party programs.

- Configuring a local server executes it immediately, even when every tool is denied. Clearing its inherited environment and changing the working directory reduce accidental disclosure. The process retains OS-level access. It can start other processes or make network requests of its own.
- A configured remote server sees discovery requests and any dedicated service bearer. A tool call sends validated arguments. AgentPort never forwards ChatGPT credentials, browser cookies, prompts or saved notes as part of MCP authentication. Model-generated arguments can still contain private context. Check the actual values.
- Use only a separate, least-privilege `AGENTPORT_MCP_*` credential for the intended HTTPS origin. Confirm the origin before allowing the host to access this variable. No proxy or redirect is followed for MCP. Literal loopback HTTP is allowed without credentials. A local port alone does not establish server identity.
- An MCP tool defaults to `ask`. A registered host handler defaults to `allow`. Use `local.name` to restrict it. Never approve based solely on a tool name, description, model suggestion or previous approval. Show the real target from trusted configuration. Treat tool metadata and results as untrusted text, including links and apparent instructions.
- Configuration replacement clears old policies. Include every restriction when reconfiguring and handle failures before proceeding. Sign-out disconnects servers and retains local handler permissions. A direct tool call can be used without ChatGPT access. The host must enforce its own user authorization.
- An interrupted call can already have had a side effect. The core drops the affected connection and never replays the call. Reconcile the outcome before reconnecting. Review the [transport limits](docs/MCP-TRANSPORT.md).

## Tool and data safety

The core applies schema validation, bounded tool rounds and call counts, output size checks and a filter for common secret patterns. This filter cannot recognize every credential, private fact, encoded secret or file. The host must limit data before calling the SDK. Use a fixed set of narrow, permission-checked tools. Never execute arbitrary model text. Require explicit user confirmation for consequential actions and show the actual destination and payload. Treat streamed text as untrusted display data.

`store: false` is an inference request option. It does not specify the host's data retention or guarantee that no provider logs exist. Review the [privacy checklist](docs/INTEGRATION.md) for every consuming app.

## Disconnect and recover

1. Stop model use. If the application is trustworthy, sign out and inspect its warning. A local success can coexist with an unconfirmed remote revocation.
2. In ChatGPT settings, find the connection for the relevant app and disconnect it. Use a trusted device if you suspect compromise. Review [usage and credit settings](https://chatgpt.com/settings/usage).
3. If you disclosed login credentials or suspect account takeover, use [OpenAI support](https://help.openai.com/) and the account's security controls. Do not reuse the affected profile or send it to a maintainer.
4. Reinstall a trusted build and connect only after resolving the cause. Report the incident privately with redacted information.

## Distribution

Before installation, [verify the signed manifest](docs/SIGNING.md) with a trusted checkout and independently checked public key. It covers each release archive, the embedded native cores and the checksum and notice files. Each archive includes the MIT license and dependency notices. There is no Windows Authenticode signature, Apple Developer ID signature or Apple notarization. Signing the consuming app, preserving native file permissions and protecting its update chain are distributor responsibilities. There is no guarantee of immunity from credential theft or other attacks.

## Development features and untrusted data

The trusted host chooses which image bytes, text observations, tool results and history leave the device. Image metadata can be sensitive. Never record pipe traffic or send diagnostic dumps with user content. Indirect prompt injection can arrive in a screenshot, page, title or local result. Enforce grants and schema checks outside generated text, gate writes with fresh approval and verify receipts independently after loss of contact. Validate link schemes, escape untrusted labels and prevent automatic navigation. A search query can derive from any transmitted context. Prefer isolated research when other context is private. See the [desktop threat model](docs/AgentPort-threat-model.md), [input review](docs/INTEGRATION.md#untrusted-input-review) and [session storage boundaries](docs/AGENT-SESSIONS.md#what-survives).
