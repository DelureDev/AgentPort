# Protocol 1 extension decisions

[Roadmap](../ROADMAP.md) · [Approved scope](AGENTPORT-1.0-SPEC.ru.md) · [Wire format](PROTOCOL.md) · [Release procedure](RELEASE.md)

## Baseline and boundaries

The Jan 1, 2027 review used 0.8.1 at `3359c9366894f3cc478c7f761216268091bcf39a`. Its chat retains user and assistant messages. Its independent runs start empty, journal local calls and support explicit recovery. Its input is text, its context estimate uses serialized bytes, and it rejects unknown provider calls. No persisted object is migrated in place.

| Feature | SDK and Core negotiate | Provider and host boundary |
| --- | --- | --- |
| [Operation readiness](PROTOCOL.md#check-whether-the-core-is-free) | `activity` → `getActivity` | Observe one pipe even during cancellation. The host still owns external effects and receipt checks. |
| One-shot inspection | `vision` → `inspectImage` | Validate locally. No tools, delegation, chat, retry, checkpoint or implicit reuse. |
| Hosted search | `webSearch` → `searchWeb` or explicit turn option | Isolated by default in standalone operations. Only completed provider search actions count. Local permissions are separate. |
| Persistent conversation | `agentSessions` → dedicated session and turn methods | Host-authorized tools only. Persist by opt-in. Recover from one encrypted session record containing the current journal. |

Check the SDK method and the corresponding flag before calling. Missing flags mean unavailable. Legacy clients retain protocol 1 and string results. Model metadata in `listModels` is optional. Missing, null or unrecognized values mean unknown. Account policy may deny an otherwise supported operation. An offline test never establishes live access.

Use the existing public OAuth endpoints and account catalog. [Plan requirements](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) require streaming, local history and disabled server conversation storage. Keep tools namespaced and send history as input. Use the [inference contract](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference), [image rules](https://developers.openai.com/api/docs/guides/images-vision) and [hosted search format](https://developers.openai.com/api/docs/guides/tools-web-search) only within that scope. Treat model-specific options as conditional. No fallback to paid endpoints or hidden model probes. Review [host obligations](INTEGRATION.md) and [SIWC terms](https://openai.com/policies/sign-in-with-chatgpt-terms/).

## Recovery contract

A session has its own UUID, owner, configuration, revision and turn history. A caller supplies a unique turn ID and expected revision. A known identical turn returns its saved state before revision comparison. Different content conflicts. A single active journal excludes concurrent edits and further turns. A lost external result requires receipt reconciliation. Only explicit resume can continue a paused turn. Separate authenticated storage keeps session lifetimes independent of the run TTL. Never compact a recovery record to fit model context. No automatic summary calls. Applications select text observations and summaries explicitly.

Treat image text, search pages, generated URLs and tool output as untrusted. They cannot change the active allowlist or grant approval. Show the user which context may reach search, allow isolated research, display citations inline, and require consent before automated work. Keep model usage, local estimates and actual subscription limits distinct.

## Upgrade rehearsal

The [offline matrix](COMPATIBILITY.md#reproduce-the-offline-matrix) uses signed 0.8.1 artifacts and a local build. See [verification](VERIFICATION.md) for the machines and revisions exercised.

| Client | Core | Local observation |
| --- | --- | --- |
| Published 0.8.1 SDKs | Development | Signed-out startup and a bounded legacy team preflight. Existing .NET application runs without recompilation. |
| Development SDKs | Published 0.8.1 | All three client families reject unsupported image, search and session methods with the respective feature error. Existing signed-out methods remain usable. |
| Development SDKs | Development | Installed client and protocol checks, including invalid input, denial and signed-out handling. Successful model responses use synthetic fixtures. |

Run `python scripts/check_upgrade.py` from a trusted checkout containing Git revision `3359c9366894f3cc478c7f761216268091bcf39a`. Cargo must already have dependencies for both lockfiles. The script runs offline with separate temporary Rust targets. It adds test-only helpers to temporary copies of the old source and the current tracked Core files. The temporary profile uses a synthetic vault key and no OAuth grant.

1. The previous Core writes an encrypted profile with a note, a saved chat and an interrupted persistent run.
2. The current Core opens the data, checks the owner, updates the note set, restores the chat, explicitly resumes the same run using a fixture and creates a separate agent session.
3. The previous Core reopens and rewrites the profile and checks the updated chat and completed run.
4. The current Core reads the legacy data and confirms that the session remains separately accessible.

This covers a specific storage round trip. It does not certify general downgrade safety, token rotation, other versions or every native credential store. Finish or reconcile pending operations before changing versions. Keep one runtime per profile and preserve a protected backup. A legacy Core cannot operate on new sessions. Never recreate an unresolved action as a new legacy task. Restore the matching build to resolve it.
