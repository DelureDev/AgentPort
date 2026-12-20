import { AgentPort, AgentPortError } from '@agentport/connector';
declare const process: { argv: string[] };
const client = new AgentPort('Offline inventory', { profile: 'inventory-ts-' + Date.now() });
try {
  await client.configureFile(process.argv[2]);
  if (!(await client.listTools()).some(t => t.name === 'inventory.stock' && t.permission === 'ask'))
    throw new Error('Inventory tool missing');
  let denied = false;
  try { await client.callTool('inventory.stock', { item: 'pencil' }); }
  catch (error) {
    if (!(error instanceof AgentPortError) || error.code !== 'permission_denied') throw error;
    denied = true;
  }
  if (!denied) throw new Error('Expected refusal');
  console.log('Refused without host approval');
  client.onApproval(p => p.server === 'inventory' && p.name === 'inventory.stock' &&
    JSON.stringify(p.arguments) === JSON.stringify({ item: 'pencil' }));
  const result = await client.callTool('inventory.stock', { item: 'pencil' });
  if (JSON.stringify(result, ['content', 'type', 'text']) !== JSON.stringify({ content: [{ type: 'text', text: '12' }] }))
    throw new Error('Unexpected inventory result');
  console.log('Approved: pencil stock = 12');
} finally { await client.close(); }
