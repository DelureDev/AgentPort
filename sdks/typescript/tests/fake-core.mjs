import readline from 'node:readline';
const lines = readline.createInterface({ input: process.stdin });
let run;
const send = frame => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...frame }) + '\n');
lines.on('line', line => {
  const frame = JSON.parse(line);
  if (typeof frame.id === 'string') { send({ id: run, result: JSON.stringify(frame.result ?? frame.error) }); return; }
  if(frame.method==='cancel') {
    for (const [method,params] of [['event',{seq:3,type:'late'}],['text',{delta:'late'}],['tool',{name:'echo',arguments:{}}],['approve',{server:'local',name:'echo',provider:'chatgpt',arguments:{}}]]) send({id:'cancel-'+method,method,params:{requestId:frame.params.id,...params}});
    return;
  }
  if (['run','searchWeb'].includes(frame.method) && frame.params.text?.startsWith('callback-')) {
    for (const seq of [1,2]) send({method:'event',params:{requestId:frame.id,seq,type:'test'}});
    if (frame.params.text !== 'callback-terminal') return;
    send({id:frame.id,result:'done'});
    for (const [method,params] of [['event',{seq:3,type:'late'}],['text',{delta:'late'}],['tool',{name:'echo',arguments:{}}],['approve',{server:'local',name:'echo',provider:'chatgpt',arguments:{}}]]) send({id:'late-'+method,method,params:{requestId:frame.id,...params}});
    return;
  }
  let result = null;
  if (['chat', 'run'].includes(frame.method) && frame.params.text === 'effort-echo') { send({ id: frame.id, result: JSON.stringify(frame.params) }); return; }
  if (frame.method === 'resumeRun' || frame.method === 'run' && frame.params.text === 'agent-test') {
    for (let seq = 1; seq <= 3; seq++) send({ method: 'event', params: { requestId: frame.id, runId: 'r1', seq, type: 'run.started' } });
    send({ id: frame.id, error: { code: -32000, data: { code: 'paused', runId: 'r1', resumable: true } } }); return;
  }
  if (frame.method === 'inspectImage' || frame.method === 'searchWeb' || /Agent(Session|Sessions|Turn)$/.test(frame.method)) {
    if (frame.params.text === 'wait') return;
    if (['inspectImage', 'searchWeb', 'sendAgentTurn', 'resumeAgentTurn'].includes(frame.method)) send({method: 'text', params: {requestId: frame.id, delta: 'new-text'}});
    if (['sendAgentTurn', 'resumeAgentTurn'].includes(frame.method)) {
      send({method: 'event', params: {requestId: frame.id, sessionId: 's1', turnId: 't1', seq: 1, type: 'turn.started'}});
      if (frame.params.text === 'tool-test') {run = frame.id; send({id:'tool-new', method:'tool', params:{requestId:frame.id,name:'echo',arguments:{value:'ok'}}}); return;}
    }
    send({id:frame.id, result: frame.method === 'listAgentSessions' ? [] : {...frame.params, sources:[{url:'https://example.com'}],searchPerformed:frame.method === 'searchWeb'}}); return;
  }
  switch (frame.method) {
    case 'pauseRun': case 'cancelRun': case 'getRun': case 'deleteRun': case 'resolveRun': result = frame.params; break;
    case 'getUsage': case 'saveChat': case 'restoreChat': case 'deleteChat': result = null; break;
    case 'listChats': result = [{chatId: 'saved', updatedAtMs: 123, turns: 2}]; break;
    case 'listRuns': result = []; break;
    case 'initialize':
      if (frame.params.profile === 'locked') { send({ id: frame.id, error: { code: -32000, data: { code: 'profile_locked' } } }); return; }
      result = { protocol: 1, version: frame.params.profile === 'v080' ? '0.8.0' : '0.8.1', ...(frame.params.profile === 'legacy' ? {} : { capabilities: { vision: frame.params.profile === 'truthy' ? 1 : true, webSearch: frame.params.profile !== 'no-search', agentSessions: true, agentTeams: true, ...(frame.params.profile === 'v080' ? {} : { agentTeamControls: true }), tokenUsage: true, chatStorage: true, longRuns: true, ultra: true, reasoningEffort: frame.params.profile !== 'disabled' } }) }; break;
    case 'getSession': case 'signIn': case 'signOut': result = { state: 'signed-out' }; break;
    case 'listModels': result = [{ slug: 'fake', display_name: 'Fake', reasoningEfforts: ['low', 'high'], defaultReasoningEffort: 'low' }, { slug: 'plain', display_name: 'Plain' }]; break;
    case 'cancel': return;
    case 'chat':
      if (frame.params.text === 'wait') return;
      if (frame.params.text === 'exit') process.exit(0);
      if (frame.params.text === 'bad') { process.stdout.write('oops\n'); return; }
      if (frame.params.text === 'huge') { process.stdout.write('x'.repeat(8 * 1024 * 1024) + '\n'); return; }
      send({ method: 'text', params: { requestId: frame.id, delta: 'hello' } });
      result = frame.params.text; break;
    case 'configure': result = { provider: frame.params.provider ?? 'chatgpt', tools: [] }; break;
    case 'listTools': result = []; break;
    case 'recall': result = 'stored'; break;
    case 'callTool':
      run = frame.id;
      send({ id: 'approve-1', method: 'approve', params: { requestId: frame.id, server: 'sample', name: frame.params.name, arguments: frame.params.arguments, provider: 'chatgpt', callId: 'member-call-1', agent: 'analyst' } }); return;
    case 'run':
      run = frame.id;
      send({ id: 'tool-1', method: 'tool', params: { requestId: frame.id, name: 'echo', arguments: { value: 'ok' }, callId: 'one', round: 1 } }); return;
  }
  send({ id: frame.id, result });
});
