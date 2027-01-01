# Protocol 1 extension decisions

[Roadmap](../ROADMAP.md) · [Approved scope](AGENTPORT-1.0-SPEC.ru.md) · [Wire format](PROTOCOL.md) · [Release procedure](RELEASE.md)

## Baseline and boundaries

The Jan 1, 2027 review used 0.8.1 at `3359c9366894f3cc478c7f761216268091bcf39a`. Its chat retains user and assistant messages. Its independent runs start empty, journal local calls and support explicit recovery. Its input is text, its context estimate uses serialized bytes, and it rejects unknown provider calls. No persisted object is migrated in place.

| Feature | SDK and Core negotiate | Provider and host boundary |
| --- | --- | --- |
| One-shot inspection | `vision` → `inspectImage` | Validate locally. No tools, delegation, chat, retry, checkpoint or implicit reuse. |
| Hosted search | `webSearch` → `searchWeb` or explicit turn option | Isolated by default in standalone operations. Only completed provider search actions count. Local permissions are separate. |
| Persistent conversation | `agentSessions` → dedicated session and turn methods | Host-authorized tools only. Persist by opt-in. Recover from one encrypted session record containing the current journal. |

Check the SDK method and the corresponding flag before calling. Missing flags mean unavailable. Legacy clients retain protocol 1 and string results. Model metadata in `listModels` is optional. Missing, null or unrecognized values mean unknown. Account policy may deny an otherwise supported operation. An offline test never establishes live access.

Use the existing public OAuth endpoints and account catalog. [Plan requirements](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) require streaming, local history and disabled server conversation storage. Keep tools namespaced and send history as input. Use the [inference contract](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference), [image rules](https://developers.openai.com/api/docs/guides/images-vision) and [hosted search format](https://developers.openai.com/api/docs/guides/tools-web-search) only within that scope. Treat model-specific options as conditional. No fallback to paid endpoints or hidden model probes. Review [host obligations](INTEGRATION.md) and [SIWC terms](https://openai.com/policies/sign-in-with-chatgpt-terms/).

## Recovery contract

A session has its own UUID, owner, configuration, revision and turn history. A caller supplies a unique turn ID and expected revision. A known identical turn returns its saved state before revision comparison. Different content conflicts. A single active journal excludes concurrent edits and further turns. A lost external result requires receipt reconciliation. Only explicit resume can continue a paused turn. Separate authenticated storage keeps session lifetimes independent of the run TTL. Never compact a recovery record to fit model context. No automatic summary calls. Applications select text observations and summaries explicitly.

Treat image text, search pages, generated URLs and tool output as untrusted. They cannot change the active allowlist or grant approval. Show the user which context may reach search, allow isolated research, display citations inline, and require consent before automated work. Keep model usage, local estimates and actual subscription limits distinct.
