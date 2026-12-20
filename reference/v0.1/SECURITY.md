> **Archived 0.1 regression fixture.** These historical instructions do not apply to the current release. Start with the [current integration guide](https://github.com/DelureDev/AgentPort/blob/main/docs/GUIDE.md) and [security policy](https://github.com/DelureDev/AgentPort/blob/main/SECURITY.md).

# Security and privacy

[Overview](README.md) · [Integration guide](GUIDE.md) · [FAQ](FAQ.md)

## Report a security issue

Never post vulnerabilities, exploit details, credentials or private data in public issues or pull requests.

1. Open [Security](https://github.com/DelureDev/AgentPort/security). Choose **Report a vulnerability** if available. [GitHub describes how private reports work](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately).
2. If the button is unavailable, create an empty **private** GitHub repository with a neutral name such as `agentport-contact`. Invite only the maintainer [@DelureDev](https://github.com/DelureDev). Wait for acceptance, verify the account and repository visibility, then open a **private** issue there. Keep the invitation and repository description free of sensitive details. Do not send binaries or grant access to existing projects.
3. Include the affected version, operating system, impact, expected behavior and redacted steps using synthetic data. Never include a real profile, screenshot, callback URL or token. If you have already disclosed a credential, follow the recovery instructions below.

Reports should target the latest 0.1.x release or main. There is no guaranteed response time. A host operator who discovers a SIWC vulnerability or breach affecting users should also promptly notify OpenAI in line with its [terms](https://openai.com/policies/sign-in-with-chatgpt-terms/).

## Trust boundaries

The user's browser, the host process, dependencies, storage and network adapters must be trustworthy. A hostile host can observe authorization requests and tokens. JavaScript private fields reduce accidental serialization. They do not isolate the connector from other code executing in that process.

| Boundary | What the connector does | What the host must do |
| --- | --- | --- |
| Authorization | Requests the app's own registration and opens the OpenAI OAuth URL through a host callback. Verifies state, S256 PKCE flow, nonce, issuer, signature, audience, subject and expiration. | Show the real app name, privacy information and requested permissions. Start from an explicit user action in a trusted process. Never collect passwords or manually pasted codes. |
| Callback | Binds a temporary listener to IPv4 loopback on a random port. Checks the request method, host and path. Returns a non-cacheable page without reflecting the code. | Never log URLs, query strings or browser history. The browser may retain the original URL. |
| Session | Separates identity from plan permission. Keeps access and refresh tokens out of the public session and discards raw ID tokens after verification. | Limit who can call the connector. Never pass the connector, storage records, transport or browser adapter across renderer IPC. Treat the optional session email as personal data. |
| Model requests | Uses HTTPS, rejects redirects and sends `store: false`. Sends the host's input, instructions, prior turns and eligible tool definitions or outputs. | Ask for consent before transmitting data, redact secrets and restrict tooling. `store: false` alone does not establish a general retention policy. |
| Tool calls | Accepts registered handlers, validates completed calls and enforces per-run budgets. Treats streamed text as text. | Treat model output as untrusted. Enforce authorization in code, minimize outputs, support cancellation and obtain approval before side effects. |

### Storage

`profileStorage(directory)` keeps tokens in memory and writes only registration metadata to `registration.json`. This metadata includes the host ID and, when available, a client ID and subject. These values may be identifying. They cannot authorize model requests. Never commit or share the directory.

With a trusted encryption adapter, `session.bin` holds the encrypted session. File replacement uses a temporary file with restrictive creation permissions. The host must create an application-owned directory, restrict Windows ACLs or POSIX permissions, and prevent concurrent writers. Do not use shared, cloud-synced or untrusted directories. Encryption does not protect against a compromised operating-system account.

The optional Electron adapter uses `safeStorage` when protected storage is available and rejects the Linux `basic_text` backend. During an outage, opening the app alone leaves an older protected file intact. A new login, invalidation or logout in memory-only mode supersedes that file. A disk failure can prevent durable cleanup. Treat storage errors as a reason to stop, repair the store and confirm remote revocation.

### Refresh and recovery

Before exchanging a refresh token, protected storage marks the old grant unusable. A received replacement can be held as an encrypted pending record, including its ID token when supplied. Verification and a successful save are required before use. A temporary key-service or write failure can be retried without resubmitting a spent token. A lost response or unreadable success requires fresh consent and a check of connected apps in ChatGPT. An explicit temporary refusal allows a retry.

Sign-out waits for an in-flight rotation and attempts to revoke the latest known refresh token. A warning means the host must explain the situation to the user. Local deletion cannot prove revocation. A malicious storage implementation can read everything it receives, including pending credentials.

### Network

The connector contacts `auth.openai.com` for authorization, token exchange, keys and revocation. Catalog and inference use `api.openai.com/v1/models` and `api.openai.com/v1/responses`. It has no project-controlled relay or telemetry. A custom `fetch` implementation can see sensitive bodies and headers. Do not instrument it with request logging.

The Electron adapter uses an isolated, memory-only Chromium network session. It restricts destinations, omits cookies, accepts explicit bearer headers only for the API origin and rejects redirects. It honors system network policy and standard TLS checks. A network with a trusted inspection certificate can potentially inspect HTTPS traffic. Networks requiring interactive proxy credentials may fail.

### Limits

Pattern checks reject some recognizable credentials in text, instructions, tool metadata and results. They cannot detect arbitrary secrets. The host must validate all input and authorize tool arguments independently. Completed model output, HTML, URLs and tool arguments are untrusted. A timeout does not reverse a side effect. Avoid running shell commands or writing files directly from model output.

## Disconnect and recover

1. Stop model requests and call `await client.signOut()`. This attempts remote revocation and clears the local session while retaining registration metadata. Surface any warning.
2. If you suspect a leak or revocation is uncertain, disconnect the application in ChatGPT settings from a trusted device. Check usage and credit settings. Contact [OpenAI Support](https://help.openai.com/) about unexpected access or charges.
3. If an actual password or recovery factor was shared, secure the affected account through its identity provider. Removing a local app or deleting a file does not establish that remote access was revoked.

## Evidence

Review [the implementation](https://github.com/DelureDev/AgentPort/tree/main/src), [synthetic security tests](https://github.com/DelureDev/AgentPort/blob/v0.1.0/tests/security.test.ts) and [verification report](https://github.com/DelureDev/AgentPort/blob/v0.1.0/VERIFICATION.md). These checks cover known failure modes. They are not an independent security audit or a guarantee about software built by third parties.
