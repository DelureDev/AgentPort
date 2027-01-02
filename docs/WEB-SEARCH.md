# Web Search

Web Search uses OpenAI's hosted `web_search` tool through the existing authenticated Responses route. It does not invoke a local function named `web_search`, fetch pages on the host, or switch to another provider. Account, workspace and model eligibility still apply. Synthetic tests establish parsing and policy behavior; availability through a real subscription is **Not run** until the owner performs an explicit account check.

## Requests

The protocol method is `searchWeb`:

```json
{"jsonrpc":"2.0","id":1,"method":"searchWeb","params":{"text":"Find the current public release notes","webSearch":"required"}}
```

Parameters are `text`, optional `model`, optional `webSearch` (`required`, `auto`, or `off`), optional `timeoutMs`, optional `maxTokens`, and optional `contextWindowTokens`. The standalone method defaults to `required`. Session requests default to `off`; enable search explicitly for a session turn. Ordinary text chat continues with search off.

`required` succeeds only when a completed search action was observed. An answer from model knowledge, an opened page, citations alone, or a started search does not establish that a search completed. `auto` permits the model to answer without searching; inspect `searchPerformed`. `off` forbids hosted search. Unsupported or unavailable search must return an explicit error, with no silent fallback to a paid API or a less restricted request.

Standalone search passes the supplied text rather than prior chat history. Session search can disclose a provider-generated query informed by session context. Tell users what context the application sends, and use standalone search with minimal text when isolation is needed. Search permission is separate from permission to execute local tools.

## Results and citations

Alongside the answer text, completion and usage fields, responses carry:

```json
{
  "searchPerformed": true,
  "searchCalls": [{"id":"ws_example","status":"completed","action":"search"}],
  "citations": [{"url":"https://example.com/notes","title":"Release notes","startIndex":0,"endIndex":7}],
  "sources": [{"url":"https://example.com/notes","title":"Release notes"}]
}
```

These are synthetic values. `searchCalls` describes hosted operations; `citations` identifies spans in the returned answer. `sources` lists source metadata actually supplied in `web_search_call.action.sources`; it can include uncited pages and can be empty even when citations exist. AgentPort does not invent a complete browsing history, publication dates, or omitted source titles.

Citation indices are **zero-based UTF-16 code units**, with an exclusive `endIndex`, across the concatenated final answer. This matches JavaScript `text.slice(startIndex, endIndex)` and .NET UTF-16 string offsets. Python should convert explicitly:

```python
def citation_text(text, citation):
    encoded = text.encode("utf-16-le")
    return encoded[2*citation["startIndex"]:2*citation["endIndex"]].decode("utf-16-le")
```

Provider scalar-value positions are converted separately for each content part, including offsets from preceding parts. Emoji can occupy two UTF-16 units; combining characters retain separate units. When explicit assistant `final_answer` messages exist, only those messages contribute text and citation offsets. Otherwise all assistant message text and refusal parts contribute. Invalid or out-of-range citation spans are omitted.

Show cited information with prominent clickable inline links. Use the supplied title as plain text, escape it for the rendering context, and do not render untrusted titles as HTML. No links are opened automatically. URLs are restricted to HTTP(S), without embedded credentials or whitespace/control characters. Source and citation metadata is allowlisted; provider query text, page bodies and arbitrary fields are not copied into these records. Returned content remains untrusted and cannot grant tools or expand permissions.

The parser deduplicates calls by ID, sources by normalized URL, and citations by normalized URL plus span. It accepts at most 128 calls, 512 sources and 512 citations, with a combined metadata budget of 1 MiB; exceeding these bounds returns `budget`. URLs are limited to 8192 UTF-8 bytes and titles to 2048 bytes. Invalid URLs are omitted; invalid titles are omitted without dropping the URL. The existing cumulative response-stream limit also applies.

## Streaming

With event delivery enabled, observed provider stages become `web_search.started`, `web_search.searching`, `web_search.completed`, or `web_search.failed`. The event contains `searchId` and the normal request/run/session/turn correlation fields provided by the protocol. Search queries, page content and raw provider errors are excluded.

Stages are deduplicated per search ID within a provider response. A terminal event cannot regress or emit again. A stream first observed at completion produces only completion; missing stages are never fabricated. A network interruption or cancellation is a request failure and does not establish that an in-flight search failed at the provider. Multiple actual search IDs remain distinct. Terminal response items can confirm stages when intermediate frames are absent. Streaming status alone never replaces terminal response validation or authorizes a local function.

## Provider contract and verification limits

Reviewed primary documentation on January 1, 2027: [Sign in with ChatGPT integration](https://developers.openai.com/cookbook/articles/sign-in-with-chatgpt), [SIWC preview limitations](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations), and [OpenAI Web Search](https://developers.openai.com/api/docs/guides/tools-web-search). The hosted tool is requested as `{"type":"web_search"}`; sources use `include:["web_search_call.action.sources"]`. These references describe provider interfaces, not proof that every account supports them.

Domain filters, explicit geography and live-access controls are not exposed by this initial protocol surface. Do not silently drop requested restrictions or claim they were applied. Existing cancellation, timeout, response-size and usage controls remain applicable. Tests must use synthetic fixtures; real account checks remain an explicit owner action, never CI activity.
