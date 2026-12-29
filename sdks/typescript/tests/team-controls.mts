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
