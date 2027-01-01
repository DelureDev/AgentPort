import { AgentPort, type AgentTeam, type TeamBudget } from '../dist/index.js';

const budget: TeamBudget = { maxModelCalls: 2, maxToolCalls: 1, maxToolRounds: 1, maxTokens: 100, maxContextBytes: 4096, maxToolResultBytes: 1024 };
const basic: AgentTeam = { stages: [[{ name: 'analyst', instructions: 'Analyze' }]] };
const team: AgentTeam = { ...basic, maxDepth: 1, maxRepeatedCalls: 0, stages: [[{ ...basic.stages[0][0], tools: ['local.double'], budget }]] };
const client = new AgentPort('Types only');
client.onApproval(request => {
  const callId: string | undefined = request.callId;
  const agent: string | undefined = request.agent;
  return callId !== undefined && agent === 'analyst';
});
client.onEvent(event => { const agent: string | undefined = typeof event.agent === 'string' ? event.agent : undefined; void agent; });
// Type checking only: never execute this fixture or make model requests.
void client.run('test', { team });

// Additive 1.0 APIs preserve typed structured results and reject unsupported overrides.
const image = new Uint8Array([255, 216, 255]);
void client.inspectImage({image, text: 'describe', detail: 'high'}).then(r => r.text);
void client.searchWeb('research', {webSearch: 'required'}).then(r => r.citations.map(c => c.startIndex));
void client.createAgentSession('assistant', {persist: true, allowedTools: ['local.read_status']}).then(r => r.revision);
void client.sendAgentTurn('s1', 't1', 0, 'task', {observations: ['screenshot summary'], toolIdentity: 'v1'});
void client.resumeAgentTurn('s1', 't1', {maxTokens: 50});
// @ts-expect-error Session mutation cannot replace model.
void client.updateAgentSession('s1', 0, {model: 'different'});
// @ts-expect-error Resume cannot override session instructions.
void client.resumeAgentTurn('s1', 't1', {instructions: 'different'});

void client.listModels().then(models => models[0].capabilities?.vision);
void client.searchWeb('research').then(r => r.searchCalls.map(c => c.action));
void client.getUsage().then(usage => {
  const count = usage?.context.estimatedInputTokens;
  if (count !== undefined) {
    // @ts-expect-error Unknown image estimates can be null.
    count.toFixed();
    if (count !== null) count.toFixed();
  }
});
