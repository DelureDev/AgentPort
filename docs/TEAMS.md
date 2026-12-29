# Run a team of agents

[Install a signed SDK](GUIDE.md#install-the-sdk) · [Run the CLI](../examples/README.md#long-running-agent-cli) · [Recovery](AGENT-RUNS.md) · [Wire format](PROTOCOL.md#agent-teams)

In 0.8.1 the host chooses who works on a task, which tools each member can request and how much work each can do. For example, an analyst and a critic work independently in the first stage. A reviewer sees both answers in the second stage. The coordinator receives all three reports, can ask the host to use approved tools and returns one final answer.

All members use the connected user's profile. Show the plan, recipients and expected number of requests before starting. The examples without member tools use **three additional model requests** plus the coordinator. A tool lookup normally requires another request so the member can read the result. Requests can consume plan allowance and extra credits. They assume an already connected client and the user's consent.

## Try it with the inventory demo

Run the [connection step](../examples/README.md#long-running-agent-cli) in an interactive terminal. Replace `YOUR_MODEL` with a slug from the returned catalog. Review the [two-stage plan](../examples/team.json) before running it.

```sh
python examples/agent_run.py --profile agent-demo run --sample --model YOUR_MODEL --team examples/team.json
```

The specialists propose a way to check the stock. They cannot see the inventory server. The coordinator can request the actual lookups. Each approval applies once. Use `get RUN_ID` in the same profile to inspect reports privately and `delete RUN_ID` to remove the saved task. The CLI enables encrypted checkpoints. SDK runs default to memory.

## Grant tools to a member

In the [tool-enabled inventory plan](../examples/team-tools.json), two readers can each request a single stock lookup per segment. The reviewer has no tools. The coordinator can check the lower-stock item. Review the trusted plan and the server configuration before starting. Authorize each named grant explicitly.

```sh
python examples/agent_run.py --profile agent-demo run --sample --model YOUR_MODEL --team examples/team-tools.json --grant pencil_reader=inventory.stock --grant pen_reader=inventory.stock
```

The CLI rejects missing, extra or duplicate grants before it starts a server. On a prompt, check the role, member, tool, call ID and arguments. Reply with `approve NUMBER` or `deny NUMBER` for that call only. Omit `--team` and `--grant` on resume. The saved plan determines the original permissions.

In an app, construct the plan in trusted host code. Register the [MCP tool and approval handler](MCP.md#run-the-sample) first. A minimal plan for one reader looks like this.

```json
{
  "maxDepth": 1,
  "maxRepeatedCalls": 0,
  "stages": [[{
    "name": "reader",
    "instructions": "Check pencil stock once and report the quantity.",
    "tools": ["inventory.stock"],
    "budget": {"maxModelCalls": 2, "maxToolCalls": 1, "maxToolRounds": 1}
  }]]
}
```

- Omit `tools` for no access. If present, supply 1–64 unique, exact names such as `local.lookup` or `inventory.stock`. Wildcards, bare tool names and provider aliases cannot grant access. A missing or denied tool fails preflight with `permission_denied`. Members cannot add tools, delegate or alter another member’s permissions.
- Use the plan to authorize a tool and the approval callback to authorize **one invocation**. When any member has a grant, every external action requires approval, including coordinator actions and tools configured as `allow`. An absent handler, exception or response other than boolean `true` denies the request.
- Show the caller and verified destination alongside the arguments. The optional `agent` field holds a member name. Its absence identifies the coordinator. Use the separate `callId` to match the request to its journal entry. Enforce argument and resource restrictions in your host and target service. A tool name alone cannot restrict the reader to a particular item.

## Define the plan in your app

These examples inherit the coordinator model. To choose another model or level, use the exact values returned by [model discovery](GUIDE.md#choose-a-reasoning-level) for the current profile.

### Python

```python
team = {"stages": [
    [{"name": "analyst", "instructions": "Compare total costs and show your arithmetic."},
     {"name": "critic", "instructions": "Look for missing assumptions and break-even points."}],
    [{"name": "reviewer", "instructions": "Recompute both proposals and flag discrepancies."}]
]}
answer = await client.run("Compare $30/month with $300/year for nine months of use.", team=team)
report = await client.get_usage()
```

The Python team dictionary uses the wire field names. For an explicit choice, set the member's `model` and `reasoningEffort`. The top-level Python keyword remains `reasoning_effort`.

### JavaScript and TypeScript

```js
const team = { stages: [
  [{ name: 'analyst', instructions: 'Compare the total costs.' },
   { name: 'critic', instructions: 'Find hidden assumptions.' }],
  [{ name: 'reviewer', instructions: 'Check the arithmetic in both reports.' }]
] }
const answer = await client.run('Compare $30/month with $300/year for nine months of use.', { team })
const report = await client.getUsage()
```

TypeScript exports `AgentTeam`, `TeamAgent` and `TeamBudget`. Each member can set `model` and `reasoningEffort`.

### C#

```csharp
var team = new AgentTeam(new TeamAgent[][] {
    new[] { new TeamAgent("analyst", "Compare the total costs."),
            new TeamAgent("critic", "Find hidden assumptions.") },
    new[] { new TeamAgent("reviewer", "Check the arithmetic in both reports.") }
});
var answer = await client.RunAsync("Compare $30/month with $300/year for nine months of use.", team: team);
var report = await client.GetUsageAsync();
```

Use the optional `Model` and `ReasoningEffort` constructor arguments to choose a member's settings. Set `Tools` and `Budget` on the member and `MaxDepth` and `MaxRepeatedCalls` on the team. See [the C# example](../sdks/dotnet/README.md#custom-agent-teams-081).

## What each member sees

| Input | Member | Coordinator |
| --- | --- | --- |
| Original task | Yes | Yes |
| Instructions | Its own | Coordinator instructions |
| Member findings | All completed earlier stages | All stages |
| Sibling results from this stage | No | Available after the stage completes |
| Selected profile notes | No | Only as selected |
| Host or MCP schemas | Granted tools only | Globally available tools |
| Raw tool requests, reasoning and receipts | Its own | Its own |

Member model requests in the same stage can run concurrently. Tool calls from members run serially after validation. A member can quote sensitive data in a finding. Exclude anything that must stay private from later stages. Later stages start only after every earlier member succeeds. A member can review an earlier draft by reading the reports. The host chooses the order. The model cannot edit the plan or recursively delegate. Treat every report as untrusted input. A recommendation to perform an action conveys no permission.

### Validation

- Pass a team on `run` only. Use one to eight nonempty stages of one or two members. Unknown keys and explicit null fields in the wire plan are rejected.
- Give each member a unique case-sensitive name matching `[A-Za-z][A-Za-z0-9_-]{0,63}`. Use public role names. Names appear in events.
- Supply nonblank `instructions` up to 32,000 UTF-8 bytes. An optional `model` is a nonblank slug up to 256 UTF-8 bytes. Omission selects the coordinator's resolved model.
- Omit `reasoningEffort` for the member's provider default. A coordinator's explicit level does not propagate. Select only levels advertised for the member model. The values `auto`, `persistent` and `ultra` are unavailable for members. Use either a host-defined team or [Ultra](PROTOCOL.md#ultra) on the coordinator.
- The core checks all pending model choices before any generation. A missing model yields `model_unavailable`. An unsupported level yields `unsupported_reasoning_effort`. An SDK connected to a core without `agentTeams` rejects teams with `unsupported_agent_teams`. With basic teams but no `agentTeamControls`, requesting grants, budgets, depth or repeat limits gives `unsupported_team_controls`.

## Budgets and repeat limits

Each member model attempt and each dispatched tool call uses one shared `maxToolCalls` slot. Each member tool batch uses one shared tool round. The core admits a parallel pair’s model requests together and checks all pending batches before dispatch. Shared limits always apply. For the single-reader plan above, allow at least three calls for a lookup, counting the two model requests. The coordinator’s own tool calls need additional slots. The defaults are 16 calls and three rounds per segment.

Member `budget` fields are optional positive integers. Omit a field to use only the shared controls.

| Field | Range | What it counts |
| --- | --- | --- |
| `maxModelCalls` | 1–512 | Model attempts by this member, including follow-ups |
| `maxToolCalls` | 1–512 | Dispatched tool calls by this member |
| `maxToolRounds` | 1–512 | Tool batches for this member |
| `maxTokens` | 1–1,000,000,000 | Reported input and output plus the estimated next input at admission |
| `maxContextBytes` | 1–8,388,608 | Serialized bytes of a single member request |
| `maxToolResultBytes` | 1–1,048,576 | Encoded tool receipts for this member in the current segment |

Each request must also fit the model window and shared context controls. Missing reported usage under a token threshold stops more work. In-flight generation or a tool reply may cross a threshold. A valid receipt stays recorded. Encoded member reports and tool results share the task result budget. A report that takes the accumulated size over 1 MiB fails the task. [Usage guide](USAGE.md)

`maxDepth` caps the number of ordered stages from 1 to 8. The default is 8. `maxRepeatedCalls` allows 0–512 **additional** calls with the same qualified name and parsed arguments across members, coordinator and explicit resumes. With grants, the default is 0. Without grants, omission preserves the original loop checks. A reused operation key for the same tool or an identical reconciled action is blocked even with a higher repeat allowance. The journal cannot recognize every semantically equivalent action. Use idempotency at the destination.

## Inspect and recover

Watch `agent.started`, `agent.tools_requested`, `agent.completed` and `agent.failed`. Only the coordinator streams text. Full `getRun` inspection includes `team.stages` with grants, segment counters and outputs. Protect this information. Use `usage.specialists` to match cumulative counts by member `callId` and `getUsage().byModel` for process-local totals across models.

1. For restart recovery, opt into `persist` and protected storage. Bind persistent host handlers with `toolIdentity`. Reopen the same app, profile and account with the original handlers and reviewed configuration. Extended checkpoints require a core supporting `agentTeamControls`. Original 0.8.0 teams can resume without gaining tool access.
2. Check `resumable`, `reason` and `recovery`. A confirmed output survives a sibling failure. A missing model reply can incur another charge. A sent action without a confirmed outcome requires [external verification](AGENT-RUNS.md#reconcile-a-missing-result) by tool, actor and operation key. Provide a verified, non-null result for that exact unknown call. Resolution does not run the tool or resume the task.
3. Explicit resume checks the original team and tool identity, MCP catalog, selected notes and pending model access. It reuses recorded receipts and renews member and shared segment allowances. Teams with member grants require fresh approval for unsent actions. Without grants, coordinator calls follow the configured `ask`, `allow` and `deny` policies. The plan and repeat history remain fixed. A single batch or request too large for a fresh member budget requires review or a new plan. Check past actions before starting any new run.
