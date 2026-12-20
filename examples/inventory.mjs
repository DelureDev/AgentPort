import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { AgentPort, AgentPortError } from '@agentport/connector';

const client = new AgentPort('Offline inventory', { profile: 'inventory-' + randomUUID() });
try {
  await client.configureFile(process.argv[2]);
  assert.ok((await client.listTools()).some(t => t.name === 'inventory.stock' && t.permission === 'ask'));
  await assert.rejects(client.callTool('inventory.stock', { item: 'pencil' }),
    error => error instanceof AgentPortError && error.code === 'permission_denied');
  console.log('Refused without host approval');
  client.onApproval(p => p.server === 'inventory' && p.name === 'inventory.stock' &&
    JSON.stringify(p.arguments) === JSON.stringify({ item: 'pencil' }));
  assert.deepEqual(await client.callTool('inventory.stock', { item: 'pencil' }),
    { content: [{ type: 'text', text: '12' }] });
  console.log('Approved: pencil stock = 12');
} finally { await client.close(); }
