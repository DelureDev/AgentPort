> **Archived 0.1 regression fixture.** These historical instructions do not apply to the current release. Start with the [current integration guide](https://github.com/DelureDev/AgentPort/blob/main/docs/GUIDE.md) and [security policy](https://github.com/DelureDev/AgentPort/blob/main/SECURITY.md).

# Frequently asked questions

[Overview](README.md) · [Integration guide](GUIDE.md) · [Security](SECURITY.md)

## Can AgentPort steal my ChatGPT account?

AgentPort does not collect passwords, one-time codes, recovery codes or browser cookies. The browser handles sign-in. The local connector exchanges a one-time authorization code directly with OpenAI. There is no AgentPort account service, analytics endpoint or credential relay in this repository.

The connected app does receive sensitive credentials. Its code, browser adapter, storage and network transport are part of the trust boundary. A malicious host can copy credentials or act with the permissions you grant. Inspect the software and its source before connecting. Never send anyone a sign-in URL or your profile directory. [Learn how to disconnect.](SECURITY.md#disconnect-and-recover)

## Can a developer see my existing ChatGPT conversations?

The connector does not import your ChatGPT history, memories, Codex credentials or browser profile. It sends the text, instructions, conversation context and tool data supplied by the host. A host app may implement its own logging, so review that app separately.

## Why does the browser return to 127.0.0.1?

An ephemeral listener receives the response on your computer. A matching state and PKCE verifier bind the response to a sign-in attempt. The return page replaces the visible URL using local JavaScript. Keep the original URL private even after it disappears. Check the host application for the final sign-in result.

## Do I need an API key or a Pro subscription?

No OpenAI API key is required. Eligibility depends on your account, workspace, region and the permissions granted. [Check current plan guidance](https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites) before purchasing a subscription. An identity-only connection cannot run model requests.

## What counts toward usage?

The connector has no separate billing service. Model requests use the account's plan when authorized. A single tool run may make up to four model requests. Review [usage settings](https://chatgpt.com/settings/usage), including additional credit spending. The library cannot tell you the exact remaining allowance and never switches to API-key billing.

## What if sign-in fails?

| Symptom | Next step |
| --- | --- |
| `invalid_grant` on sign-in | Start a new sign-in. Do not copy or reuse the callback. |
| `3p_delegated_access_policy_denied` | Check the selected workspace. Ask its administrator to review external app access. |
| `unsupported_country_region_territory` | Check [supported locations](https://help.openai.com/en/articles/7947663-chatgpt-and-openai-api-supported-countries-and-territories). Contact [OpenAI Support](https://help.openai.com/) if the region appears incorrect. A plan upgrade does not remove regional restrictions. |
| Browser approval succeeds but the app cannot connect | The app makes separate requests. Check the host's network policy and TLS configuration. Electron hosts can use the provided adapter. |
| `signed-in-no-plan` | Ask the user whether they want to authorize plan usage. Request consent again only on their action. |
| `limit` | Review usage before resuming. Repeated sign-ins do not restore allowance. |

For troubleshooting, share a sanitized error code, HTTP status, connector version and operating system. Never include a sign-in screenshot, real tokens, private messages or a network trace.

## Can I share one login between apps or users?

Use separate registrations and private storage. Do not share tokens, pool subscriptions or expose a general-purpose API gateway. Read the [Sign in with ChatGPT Terms](https://openai.com/policies/sign-in-with-chatgpt-terms/) before integrating.

## Why are there no desktop apps or installation binaries?

This repository distributes a connector for developers. The [integration guide](GUIDE.md) covers both plain Node and Electron. Automated tests use simulated services. Only the optional [owner-operated release check](https://github.com/DelureDev/AgentPort/blob/v0.1.0/RELEASE.md#owner-operated-check-on-windows) uses a real account.
