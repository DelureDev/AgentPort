# Run a team of agents

[Install a signed SDK](GUIDE.md#install-the-sdk) · [Run the CLI](../examples/README.md#long-running-agent-cli) · [Recovery](AGENT-RUNS.md) · [Wire format](PROTOCOL.md#agent-teams)

In 0.8.0 the host can choose exactly who works on a task. For example, an analyst and a critic work independently in the first stage. A reviewer sees both answers in the second stage. The coordinator receives all three reports, can ask the host to use approved tools and returns one final answer.

All members use the connected user's profile. Show the plan, recipients and expected number of requests before starting. The examples below each use **three additional model requests** plus the coordinator. Requests can consume plan allowance and extra credits. They assume an already connected client and the user's consent.

## Try it with the inventory demo

Run the [connection step](../examples/README.md#long-running-agent-cli) in an interactive terminal. Replace `YOUR_MODEL` with a slug from the returned catalog. Review the [two-stage plan](../examples/team.json) before running it.

```sh
python examples/agent_run.py --profile agent-demo run --sample --model YOUR_MODEL --team examples/team.json
```

The specialists propose a way to check the stock. They cannot see the inventory server. The coordinator can request the actual lookups. Each approval applies once. Use `get RUN_ID` in the same profile to inspect reports privately and `delete RUN_ID` to remove the saved task. The CLI enables encrypted checkpoints. SDK runs default to memory.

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

TypeScript exports `AgentTeam` and `TeamAgent`. Each member can set `model` and `reasoningEffort`.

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

Use the optional `Model` and `ReasoningEffort` constructor arguments to choose a member's settings.

## What each member sees

| Input | Member | Coordinator |
| --- | --- | --- |
| Original task | Yes | Yes |
| Instructions | Its own | Coordinator instructions |
| Member findings | All completed earlier stages | All stages |
| Sibling results from this stage | No | Available after the stage completes |
| Selected notes and host or MCP tools | No | Only as configured and authorized |

The core sends each member one request. A second member in the same stage runs concurrently. Later stages start only after every earlier member succeeds. A member can review an earlier draft by reading the reports. The host chooses the order. The model cannot edit the plan or recursively delegate. Treat every report as untrusted input. A recommendation to perform an action conveys no permission.

### Validation

- Pass a team on `run` only. Use one to eight nonempty stages of one or two members. Unknown keys and explicit null fields in the wire plan are rejected.
- Give each member a unique case-sensitive name matching `[A-Za-z][A-Za-z0-9_-]{0,63}`. Use public role names. Names appear in events.
- Supply nonblank `instructions` up to 32,000 UTF-8 bytes. An optional `model` is a nonblank slug up to 256 UTF-8 bytes. Omission selects the coordinator's resolved model.
- Omit `reasoningEffort` for the member's provider default. A coordinator's explicit level does not propagate. Select only levels advertised for the member model. The values `auto`, `persistent` and `ultra` are unavailable for members. Use either a host-defined team or [Ultra](PROTOCOL.md#ultra) on the coordinator.
- The core checks all pending model choices before any generation. A missing model yields `model_unavailable`. An unsupported level yields `unsupported_reasoning_effort`. With an older core, a current SDK rejects the team with `unsupported_agent_teams`.

## Budgets, results and recovery

Each member attempt uses one shared call slot and zero tool rounds. For three specialists and two coordinator lookups, allow at least five calls. The default is 16. The core admits a parallel pair together, including the combined estimated input against the segment token threshold. Each member is subject to the time limits, context byte limit and the smaller of its model window and the configured window. In-flight output can exceed a token threshold. [Usage guide](USAGE.md)

The result budget includes encoded member outputs. All member outputs together have a hard 1 MiB cap. The coordinator and later stages receive complete reports. Keep findings short. If a smaller result budget pauses the task, review the data before raising it. Oversized reports beyond the hard cap terminate the task.

Watch `agent.started`, `agent.completed` and `agent.failed`. Only the coordinator streams text. Full `getRun` inspection includes `team.stages` and the member outputs, which can contain sensitive data. Use `usage.specialists` to match counts by `callId` and `getUsage().byModel` for process-local totals across models. A model may omit counts.

An interrupted member can incur a charge without delivering an answer. Inspect the run and request explicit resume only when eligible. Completed outputs survive a failed sibling. The next attempt runs only missing work, checks pending model access again and preserves the original team. No replacement plan is accepted on resume. To survive process exit, enable `persist` with protected storage and use a team-capable core on restart. Never replay an unresolved host action. Follow [reconciliation guidance](AGENT-RUNS.md#reconcile-a-missing-result).
