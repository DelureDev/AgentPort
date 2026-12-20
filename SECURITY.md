# Security and privacy

[Overview](README.md) · [Integration guide](GUIDE.md) · [FAQ](FAQ.md)

## Report a security issue

Never post vulnerabilities, exploit details, credentials or private data in public issues or pull requests.

1. Open [Security](https://github.com/DelureDev/AgentPort/security). Choose **Report a vulnerability** if available. [GitHub describes how private reports work](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately).
2. If the button is unavailable, create an empty **private** GitHub repository with a neutral name such as `agentport-contact`. Invite only the maintainer [@DelureDev](https://github.com/DelureDev). Wait for acceptance, verify the account and repository visibility, then open a **private** issue there. Keep the invitation and repository description free of sensitive details. Do not send binaries or grant access to existing projects.
3. Include the affected version, operating system, impact, expected behavior and redacted steps using synthetic data. Never include a real profile, screenshot, callback URL or token. If you have already disclosed a credential, follow the recovery instructions below.

Reports should target the latest 0.2.x release or main. There is no guaranteed response time. A host operator who discovers a SIWC vulnerability or breach affecting users should also promptly notify OpenAI in line with its [terms](https://openai.com/policies/sign-in-with-chatgpt-terms/).

## Trust boundaries

The user trusts the installed host app, the local Rust core, the browser, the OS account and their update channels. The SDK talks to one child process through private pipes. There is no AgentPort account server, developer key or telemetry endpoint. The only listener belongs to an active sign-in and binds an ephemeral IPv4 loopback port.

The core owns OAuth credentials. SDK methods never return a verifier, callback URL, ID token, access token or refresh token. A session can disclose the user's email address. Treat prompts, deltas, tool data and the profile identifier as sensitive. Never record pipe traffic, browser URLs, authorization headers, full service errors or private data in analytics and crash reports.

**A child process is not a security sandbox.** A hostile host can replace an executable, call methods on the user's behalf, access local resources or misuse results. App names and profiles separate registrations for cooperating applications. They do not authenticate a local caller. Other software running with the same OS privileges may be able to access files, the credential store, memory or browser data. Verify the app and distributor before authorizing it. Run under a dedicated OS account when stronger isolation is required.

## Authentication and storage

- Sign-in opens the system browser at `https://auth.openai.com`. The core uses per-attempt state, nonce and S256 PKCE, validates the callback host and path and checks signed identity claims. Browser completion is provisional until the token exchange and verification finish.
- The core sends credentials through its configured HTTPS calls to OpenAI. Automatic HTTP redirects are disabled. Trust the machine's certificate roots, proxy configuration and browser. Network inspection software on managed devices may see traffic. Model requests use `https://api.openai.com/v1`.
- A per-profile random key protects the AES-256-GCM record. The key is held by Windows Credential Manager, macOS Keychain or Linux Secret Service. The record lives under the OS local data directory at `AgentPort/oauth/<profile digest>/session.enc`. Do not copy, sync or share that directory. A file lock excludes concurrent owners.
- Fresh sessions can fall back to memory with a warning when the vault is unavailable. An existing protected record that cannot be opened fails closed. A storage failure can require sign-in again. Refresh rotation retires the old grant before sending a request. Pending replacements cannot authorize inference until verified.
- Sign-out removes the local grant first and attempts revocation when a refresh token is available. The installation registration, account binding, protected key, directory and lock file may remain. Closing a client ends the process and clears in-memory conversation state. It preserves any saved grant.

See the [authentication implementation notes](docs/AUTH.md) and [host responsibilities](INTEGRATION.md).

## Tool and data safety

The core applies schema validation, bounded tool rounds and call counts, output size checks and a filter for common secret patterns. This filter cannot recognize every credential, private fact, encoded secret or file. The host must limit data before calling the SDK. Use a fixed set of narrow, permission-checked tools. Never execute arbitrary model text. Require explicit user confirmation for consequential actions and show the actual destination and payload. Treat streamed text as untrusted display data.

`store: false` is an inference request option. It does not specify the host's data retention or guarantee that no provider logs exist. Review the [privacy checklist](INTEGRATION.md) for every consuming app.

## Disconnect and recover

1. Stop model use. If the application is trustworthy, sign out and inspect its warning. A local success can coexist with an unconfirmed remote revocation.
2. In ChatGPT settings, find the connection for the relevant app and disconnect it. Use a trusted device if you suspect compromise. Review [usage and credit settings](https://chatgpt.com/settings/usage).
3. If you disclosed login credentials or suspect account takeover, use [OpenAI support](https://help.openai.com/) and the account's security controls. Do not reuse the affected profile or send it to a maintainer.
4. Reinstall a trusted build and connect only after resolving the cause. Report the incident privately with redacted information.

## Distribution

Release archives have SHA-256 digests and include the MIT license and dependency notices. Verify digests through a trusted channel. The native binaries have no publisher signature or Apple notarization. Signing the consuming app, preserving native file permissions and protecting its update chain are distributor responsibilities. There is no guarantee of immunity from credential theft or other attacks.
