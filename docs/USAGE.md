# Token usage, context and saved chats

[Install a signed SDK](GUIDE.md#install-the-sdk) · [Run and resume a task](AGENT-RUNS.md) · [Protocol](PROTOCOL.md#usage-and-saved-chats)

AgentPort 0.8.1 keeps existing text returns. The calls below assume a connected client and the user’s permission to send a message and save the conversation. Each example makes a real model request that can consume plan allowance. A local token threshold cannot guarantee a bill or a remaining plan quota.

A [team member’s budget](TEAMS.md#budgets-and-repeat-limits) can lower its model, tool, context and token allowances. Check `getRun.team.stages` for each member’s current segment counters and `usage.specialists` for cumulative model counts across retries. A member’s `tokensUsed` is null if any request has no reported usage.

## Read the latest report

```python
reply = await client.chat("Explain the decision in two sentences.",
                          max_tokens=12000, context_window_tokens=32000,
                          auto_compact=True)
usage = await client.get_usage()
if usage:
    counts = usage["totals"]
    print(counts["totalTokens"], counts["reportedRequests"], counts["requests"])
    print(usage["context"], usage["warnings"])
await client.save_chat("decision-1")
```

```ts
const answer = await client.chat("Explain the decision in two sentences.", {
  maxTokens: 12000, contextWindowTokens: 32000, autoCompact: true
})
const usage = await client.getUsage()
console.log(usage?.totals, usage?.context, usage?.warnings)
await client.saveChat("decision-1")
```

```csharp
var answer = await client.ChatAsync("Explain the decision in two sentences.",
    maxTokens: 12000, contextWindowTokens: 32000, autoCompact: true);
var usage = await client.GetUsageAsync();
Console.WriteLine(usage?["totals"]);
await client.SaveChatAsync("decision-1");
```

Read after each turn, including a budget error. `getUsage` returns null before the first attempt and can be null after early validation failure. The latest report includes `model`, `runId` (null for ordinary chat) and these fields.

| Field | Meaning |
| --- | --- |
| `totals` | Cumulative recorded counts for a task across resumes, or one ordinary chat turn |
| `segment` | Counts since starting or explicitly resuming |
| `coordinator`, `specialists` | Counts for the main model and each Ultra delegate or [team member](TEAMS.md) by `callId`, including retries. Named members also report `stage`, `name` and `model` |
| `byModel` | Counts per selected model in this client process and profile. A reopened process starts fresh. Available on `getUsage` only |
| `context` | Estimated coordinator input, effective window, fill percentage and window source |
| `maxTokens`, `remainingTokens` | Local segment threshold and remaining reported allowance. Remaining is null with no budget or incomplete segment usage |
| `compactions`, `warnings` | Context reductions and warning codes. Keep these visible to the user |

Each count includes `requests` (attempts), `reportedRequests`, `inputTokens`, `outputTokens`, `totalTokens` and `cachedInputTokens`. Cached input is a subset of input, already counted once. Cache counts are null if absent or incomplete. Counts come from terminal [Responses usage](https://developers.openai.com/api/reference/resources/responses/methods/create). Missing reports do not add guessed tokens. Compare the two request counts before displaying totals. A checkpoint records an attempt just before dispatch. A crash can leave an attempt without proof that the provider received it. No provider requests are made to read usage.

Use `getRun` for a saved task’s full `usage`, or `listRuns` for summaries without specialist details. An old checkpoint can only report activity measured since upgrade. Usage is scoped to the current account and application. It excludes other clients and any work performed by external tools themselves.

## Thresholds and warnings

The same options apply to chat, run and resume. Python uses snake case. Defaults preserve existing behavior. A resume inherits configured options and starts a fresh segment. Choose the next budget before resuming.

- `maxTokens` accepts 1 through 1,000,000,000. The core compares prior reported input plus output and the estimated next input against the threshold. Two parallel specialists must fit together. A team checks each request against its own model window and the shared override. The context display describes the coordinator. Reported counts for each model include its own team requests. A completed answer is returned even if the request crossed the threshold. In-flight generation can exceed it because this [plan endpoint](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) excludes `max_output_tokens`. No output limit is sent.
- `tokens_near_limit` starts at 80% of reported segment use. `token_limit` pauses a run before more requests or a pending batch when the threshold is reached, or when the next estimated input leaves no headroom. `usage_unavailable` means at least one attempt lacks valid counts. With a configured budget, missing counts in the current segment block further work. Inspect the reason and authorize a fresh segment explicitly. An ordinary chat has no resumable run.
- `contextWindowTokens` accepts 256 through 100,000,000. The smaller of this setting and a valid catalog `context_window` applies. The source is `override`, `catalog` or `unknown`. No window is inferred from a model name. Without either input, `windowTokens` and `percent` are null. The existing byte limit still applies.
- `estimatedInputTokens` is the ceiling of UTF-8 bytes in the serialized request divided by three. It includes schemas and envelopes. This is a rough estimate, especially for code, non-Latin text and encrypted reasoning. It is never added to reported usage. `context_near_limit` starts at 80%. `context_limit` stops a request that does not fit. The provider may enforce different limits.
- `autoCompact` defaults to false. When enabled the core replaces repeated identical tool results with references. At 80% of the smaller byte or estimated token window, it trims complete oldest chat turns or shortens older results of reviewed independent reads and delegates. In chat the shorter history becomes active only after a successful answer. Preserve a named snapshot first if you need all earlier messages. In a task, the original journal, writes, call IDs, reasoning envelopes, current request and latest round stay intact. The model sees a marked excerpt for a shortened result. `context_compacted` signals a reduction. No extra inference or automatic replay is involved. If the protected content still does not fit, review the task before continuing.

## Saved chats

Use a connected profile with protected local storage. Saving and restoring never call the model. The next chat turn can send restored history to the provider. Restoring replaces the in-memory conversation. Save unsaved work first. Saving again under the same name replaces that snapshot.

| Python | Node.js | .NET |
| --- | --- | --- |
| `save_chat(id)` | `saveChat(id)` | `SaveChatAsync(id)` |
| `list_chats()` | `listChats()` | `ListChatsAsync()` |
| `restore_chat(id)` | `restoreChat(id)` | `RestoreChatAsync(id)` |
| `delete_chat(id)` | `deleteChat(id)` | `DeleteChatAsync(id)` |

IDs allow 1–64 ASCII letters, digits, hyphens and underscores. Each profile and account can hold 100 named encrypted snapshots up to 4 MiB each. Listing exposes only the ID, last update in Unix milliseconds and turn count. There is no automatic expiration. Snapshot contents may include sensitive text and model outputs, including delegated results. Selected notes are not copied as separate history entries, but an answer can repeat them. Neither saved model selection nor past usage is restored.

`clear` clears the active conversation. Closing or signing out leaves snapshots on disk. Delete saved copies explicitly while connected and use `clear` to remove active text. `chat_storage_unavailable` means the protected store or required grant is missing. `chat_limit` indicates capacity, `chat_not_found` an absent snapshot and `chat_storage` a storage or integrity failure. No plaintext fallback is used. See [security and retention](../SECURITY.md#saved-conversations).

## Development extensions

[Vision](VISION.md) keeps transport size and model-specific image estimates separate. A missing estimate is null, including context percentage. [Agent Sessions](AGENT-SESSIONS.md) return a run-style report per turn and cumulative counts on session inspection. Compare requests to reported requests before interpreting totals. A resumed segment can start a new budget while preserving earlier usage. Whole-turn projection never deletes an action journal. Neither token counts nor percentages establish remaining subscription quota.
