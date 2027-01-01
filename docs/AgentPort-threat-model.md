# AgentPort 1.0 desktop data flows

## Executive summary

A user can select a legitimate image, consult a real page or call an approved tool and still receive misleading instructions. The most consequential decision is whether the application lets that content trigger a new disclosure or a write. Keep transmission, action approval and recovery separate. A second risk is an effect that succeeds just before a connection fails. Persist its status, reconcile the external receipt and obtain a new decision before continuing.

## Scope and assumptions

The owner confirmed the [approved scope](AGENTPORT-1.0-SPEC.ru.md#section-11) for this assessment. The host is a trusted desktop application running as the user, each user supplies their own eligible account, and the host controls which tools and observations are available. Image contents, search results, citations, generated text, tool outputs and reopened history are untrusted.

The review covers the released protocol family and the proposed 1.0 methods in the SDKs and local Core. It excludes a compromised OS, control of the user's account, hosting AgentPort for remote tenants, and the provider's internal infrastructure. The [release controls](RELEASE.md) cover build and distribution separately. CI, fixtures and the optional owner checks are outside the normal runtime path. An actual application review must establish which tools can change state, who can see its logs and how it stores its own copies. A shared workstation, remote service or untrusted plugin host would require a new assessment.

## System model

### Primary components

The application embeds one of the [three clients](../sdks/), starts a local Rust [Core](../core/src/main.rs) and negotiates protocol 1. The [dispatcher](../core/src/protocol.rs) routes account, session, model and tool operations. The [engine](../core/src/engine/) maintains context, grants, usage and journals. [Authentication](../core/src/auth.rs) owns the user grant. A [vault](../core/src/auth/vault.rs) protects persisted records. Individual [MCP clients](../core/src/mcp.rs) connect to configured services.

### Data flows and trust boundaries

- User → host. Local input and files arrive under the host's OS permissions. The host selects bytes and explains where they will go. Cap reads before allocating and remove sensitive metadata as appropriate.
- Host → Core. Local JSON-RPC over private child pipes carries text, images, options, receipts and callbacks. The 8 MiB frame limit is separate from the [image decoder limits](../core/src/engine/runs/vision.rs). There is no remote authentication or encryption layer on this private channel. Never proxy it over a network.
- Browser → Core → provider. A loopback callback participates in the [OAuth flow](../core/src/auth.rs). State, PKCE and identity checks protect the exchange. The [HTTPS client](../core/src/api.rs) uses bearer authorization, deadlines and disabled redirects. Cancellation and local budgets limit work. Only the provider can report account restrictions.
- Core → provider → host. Selected observations, images or context can leave the device. Streaming events arrive over HTTPS. The [parser](../core/src/stream.rs) and [search report](../core/src/search.rs) check response shape and bound metadata. Hosted search can derive a query from the transmitted context. Labels, URLs and answers still need safe rendering.
- Core ↔ host tools and MCP. Validated arguments cross the pipe or an explicitly configured transport. Local handlers run under host permissions. MCP uses a direct child with a reduced environment or HTTPS, with HTTP allowed for numeric loopback. Server credentials are separate from the provider grant. [Per-tool policy](../core/src/engine/registry.rs), schemas, deadlines and run limits apply.
- Core ↔ local storage. Account, note, chat, run and session records have distinct lifetimes. OS key storage and authenticated encryption protect persisted content. [Session snapshots](../core/src/engine/runs/sessions.rs) check ownership and revisions and reserve capacity. Encryption cannot establish that an entire restored directory is the newest copy.

#### Diagram

```mermaid
flowchart LR
  subgraph Device
    User -->|selection| Host
    Host -->|requests| Core
    Core -->|events| Host
    Core -->|records| Vault
    Vault -->|history| Core
    Core -->|approval| Host
    Host -->|decision| Core
  end
  subgraph Services
    Provider -->|queries| Search
    Search -->|sources| Provider
    MCP
  end
  Core -->|context| Provider
  Provider -->|responses| Core
  Core -->|arguments| MCP
  MCP -->|results| Core
```

## Assets and security objectives

| Asset | Why it matters | Security objective (C/I/A) |
| --- | --- | --- |
| Provider and MCP grants | They confer access under distinct identities | Confidentiality and integrity |
| Selected images, queries and private context | A single upload can include unrelated personal information | Confidentiality |
| Approvals, operation identity and receipts | They govern effects in other systems | Integrity and availability |
| Encrypted chat, session and run records | Users rely on correct recovery after a crash | Confidentiality, integrity and availability |
| Local resources and subscription capacity | Repeated work can interrupt the host or consume a plan | Availability and integrity |

## Attacker model

### Capabilities

An external author can influence documents, page contents, search labels or a tool result. A configured server can change its catalog, delay responses or return malformed data. An interruption can happen after a service accepts an action. A user can also accidentally select a private image or disclose too much context.

### Non-capabilities

Model output has no direct filesystem, browser, approval or vault API. It cannot change a trusted host's policy by declaring a tool safe. A local executable selected by the host already has OS-level capabilities. Restrict its privileges separately. These controls do not protect a user against a malicious application running as that user.

## Entry points and attack surfaces

| Surface | How reached | Trust boundary | Notes | Evidence |
| --- | --- | --- | --- | --- |
| Request and callback frames | SDK methods and handler replies | Host ↔ Core | Validate type, size, request ID and cancellation | [read_frames](../core/src/main.rs), [serve](../core/src/protocol.rs) |
| Image and search methods | One-shot operations or selected observations | Local data → provider | Bound decoding and explicitly select context | [isolated](../core/src/engine/runs/isolated.rs), [validate](../core/src/engine/runs/vision.rs) |
| Event stream and citations | Provider output | Provider → app | Check terminal events and render as data | [stream](../core/src/stream.rs), [report](../core/src/search.rs) |
| Discovery and invocation | Configuration, direct calls and agent turns | Host, server and Core | Discovery starts a process or network connection before any tool approval | [registry](../core/src/engine/registry.rs), [transport](../core/src/mcp.rs) |
| Resume, compact and delete | Session and run APIs | Host ↔ local records | Recovery status and history have distinct retention | [sessions](../core/src/engine/runs/sessions.rs), [runs](../core/src/engine/runs.rs) |
| OAuth callback and diagnostics | Browser or user-run doctor | Local user ↔ Core | Keep tokens and request bodies out of logs | [auth](../core/src/auth.rs), [doctor](../sdks/python/agentport/_doctor.py) |

## Top abuse paths

1. A page or screenshot embeds an instruction → the model proposes a write → an overbroad host grant lets it affect a user resource.
2. A private observation is included in a session → hosted search is enabled → an external query carries more context than the user intended.
3. A misleading citation reaches the host → the host renders active content or automatically follows a link → the user visits an unintended destination.
4. A tool completes a write → the reply is lost → an application repeats the action without reconciliation.
5. The host trusts a new executable or changed destination → discovery or a later call reaches a different security principal → data leaves the expected boundary.
6. A malformed image or large response reaches the parser → excessive work or storage pressure interrupts processing → the app loses availability.
7. A host saves diagnostics or reuses history → private content survives outside the selected session → a later reader sees unintended material.

## Threat model table

Priorities below describe deployment risks under the stated assumptions. They are separate from findings on a specific application.

| Threat ID | Threat source | Prerequisites | Threat action | Impact | Impacted assets | Existing controls (evidence) | Gaps | Recommended mitigations | Detection ideas | Likelihood | Impact severity | Priority |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| TM-001 | Indirect instructions | Host exposes a write | Propose an unintended operation | External state changes | Grants, receipts | [Policy and validation](../core/src/engine/registry.rs), [batch dispatch](../core/src/engine/runs.rs) | Registered local handlers default to allow | Configure ask before registration, show exact effect and destination | Synthetic refusal and approval counts | Medium, generated requests are normal | High, writes may be irreversible | high |
| TM-002 | Excess context | Search or image use enabled | Disclose unrelated data | Private information leaves device | Images, queries | [One-shot isolation](../core/src/engine/runs/isolated.rs), explicit observations | Metadata and inferred queries can include private details | Minimize and preview input, isolate research | Check synthetic outgoing bodies and replay | Medium, users combine topics | High, disclosure cannot be recalled | high |
| TM-003 | Untrusted citations | Active rendering | Misrepresent a destination | Unintended navigation | User trust, session | [URL and label validation](../core/src/search.rs) | Scheme checks do not certify targets | Escape labels, show host and require a gesture | Inert rendering and control-character tests | Medium, arbitrary page authors | Medium, depends on renderer | medium |
| TM-004 | Failed exchange | External action in progress | Duplicate a committed write on restart | Repeated effects or cost | Receipts, account capacity | [Journal](../core/src/engine/runs/journal.rs), [unknown-state recovery](../core/src/engine/runs.rs) | No atomic transaction across services | Reconcile at destination, use app operation keys and explicit resume | Interrupt after dispatch and compare effect counts | Low with the journal, higher if bypassed | High, rollback may be impossible | high |
| TM-005 | Untrusted integration | Host configures a service | Change executable, tenant or target | Access wrong resources | Credentials, tool parameters | [Discovery and fingerprints](../core/src/engine/registry.rs), [transport](../core/src/mcp.rs) | Same path or schema cannot attest business identity | Review installation before discovery, bind toolIdentity to tenant and configuration | Test changed identity and disconnected grants | Low for reviewed configuration | High, a local program has OS access | high |
| TM-006 | Oversized input | Image, event or result supplied | Exhaust local resources | Session interruption | Memory, disk, availability | [Decoder limits](../core/src/engine/runs/vision.rs), [receipt reservation](../core/src/engine/runs/sessions.rs) | Host buffers and multiple profiles add memory | Limit concurrency, cap file reads and app queues | Measure high-water marks and rejected counts | Medium, large data is common | Medium, bounded work still costs time | medium |
| TM-007 | Retained records | Logging or recovery enabled | Retain private text across lifetimes | Unintended disclosure or stale state | Vault, host logs | [Encrypted records](../core/src/auth/vault.rs), [owner checks](../core/src/engine/runs/sessions.rs) | Host copies and whole-directory rollback remain possible | Disable pipe logging, separate profiles and document retention | Synthetic canaries and reopen tests | Low with a private host | High for sensitive data | medium |

## Criticality calibration

- **Critical** would include cross-owner disclosure of a reusable grant or unrestricted execution without an authorized host capability.
- **High** includes unintended writes to a trusted service or transmission of a private image to an unintended recipient.
- **Medium** includes a bounded loss of availability or an unsafe display decision requiring further user interaction.
- **Low** includes a confusing but inert label or a short delay while an unused session expires.

## Focus paths for security review

| Path | Why it matters | Related Threat IDs |
| --- | --- | --- |
| [Host consent](INTEGRATION.md#untrusted-input-review) and [MCP](MCP.md) | Check identity, permission defaults and practical consent in the integrating application | TM-001, TM-005 |
| [Vision](VISION.md), [search](WEB-SEARCH.md) and [example hosts](../examples/agent-sessions/) | Check what leaves the device, what is retained and how answers are shown | TM-002, TM-003, TM-007 |
| [Journal regressions](../core/src/engine/tests/sessions/reliability.rs) and [mixed workload](../core/src/engine/tests/sessions/workload.rs) | Verify uncertain effects stop, completed turns deduplicate and receipts fit | TM-004, TM-006 |
| [Account separation](../core/src/auth.rs) and [vault](../core/src/auth/vault.rs) | Exercise profile and owner changes with temporary credentials | TM-005, TM-007 |

## Notes on use

This internal assessment covers runtime entry points and maps each boundary to a risk and a control. The desktop assumptions were confirmed for the pilot. Review the actual app's tool list, retention, rendering and approval UX before distribution. Keep [offline results](VERIFICATION.md), [voluntary live evidence](LIVE-CHECKS.md) and an independent pre-release security assessment distinct. Report suspected security defects through the [private channel](../SECURITY.md#report-a-security-issue).
