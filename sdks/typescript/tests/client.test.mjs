import { test, mock } from 'node:test';
import assert from 'node:assert/strict';
import childProcess from 'node:child_process';
import fs from 'node:fs';
import { syncBuiltinESMExports } from 'node:module';
import { fileURLToPath } from 'node:url';
const realSpawn = childProcess.spawn;
mock.method(childProcess, 'spawn', (_file, _args, options) => realSpawn(process.execPath, [fileURLToPath(new URL('./fake-core.mjs', import.meta.url))], options));
// Executable mode probing is synthetic here; native layout is checked by install smoke.
mock.method(fs, 'statSync', () => ({ mode: 0o644 }));
mock.method(fs, 'chmodSync', () => {});
syncBuiltinESMExports();
const { AgentPort, AgentPortError } = await import('../dist/index.js');

test('emitted declarations expose additive team controls and actor identity', () => {
  childProcess.execFileSync(process.execPath, [fileURLToPath(new URL('../node_modules/typescript/bin/tsc', import.meta.url)),
    '--noEmit', '--strict', '--target', 'ES2022', '--module', 'NodeNext',
    fileURLToPath(new URL('./team-controls.mts', import.meta.url))]);
});

test('team controls forward exactly and a 0.8.0 core rejects controls only', async () => {
  const member = { name: 'analyst', instructions: 'Analyze' };
  const basic = { stages: [[member]] };
  const controls = [{ ...basic, maxDepth: 1 }, { ...basic, maxRepeatedCalls: 0 },
    ...[{ tools: [] }, { tools: ['local.double', 'catalog.search'] }, { budget: {} },
      { budget: { maxModelCalls: 2, maxToolCalls: 3, maxToolRounds: 1, maxTokens: 100, maxContextBytes: 4096, maxToolResultBytes: 1024 } }].map(p => ({ stages: [[{ ...member, ...p }]] }))];
  const client = new AgentPort('Test');
  const older = new AgentPort('Test', { profile: 'v080' });
  try {
    for (const team of controls) assert.deepEqual(JSON.parse(await client.run('effort-echo', { team })).team, team);
    assert.deepEqual(JSON.parse(await older.run('effort-echo', { team: basic })).team, basic);
    for (const team of controls) await assert.rejects(older.run('effort-echo', { team }), { code: 'unsupported_team_controls' });
  } finally { await client.close(); await older.close(); }
});

test('approval preserves member identity and denies explicitly', async () => {
  const client = new AgentPort('Test'); const seen = [];
  try {
    client.onApproval(p => { seen.push(p); return false; });
    assert.equal(await client.callTool('sample.echo', { value: 2 }), 'false');
    assert.equal(seen[0].callId, 'member-call-1'); assert.equal(seen[0].agent, 'analyst');
    assert.deepEqual(seen[0].arguments, { value: 2 });
  } finally { await client.close(); }
});

test('malformed configuration does not expose file contents', async () => {
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const root = fs.mkdtempSync(join(tmpdir(), 'config-check-'));
  const config = join(root, 'bad.json');
  const client = new AgentPort('Test');
  try {
    fs.writeFileSync(config, '{"private-marker": }');
    await assert.rejects(client.configureFile(config), { code: 'invalid_params', message: 'invalid_params' });
  } finally { await client.close(); fs.unlinkSync(config); fs.rmdirSync(root); }
});

test('session, concurrent chat, options, streaming, models and lifecycle', async () => {
  const client = new AgentPort('Test');
  try {
    assert.equal((await client.getSession()).state, 'signed-out');
    const deltas = [];
    assert.deepEqual(await Promise.all([client.chat('one', { onText: value => deltas.push(value), model: 'fake', instructions: 'test', timeoutMs: 1000 }), client.chat('two')]), ['one', 'two']);
    assert.deepEqual(deltas, ['hello']);
    assert.equal((await client.listModels())[0].slug, 'fake');
    await client.clear(); await client.resumeAfterLimit(); await client.signOut();
  } finally { await client.close(); await client.close(); }
  await assert.rejects(client.chat('closed'), AgentPortError);
});
test('initialization errors retain the safe core code', async () => {
  const client = new AgentPort('Test', { profile: 'locked' });
  try { await assert.rejects(client.getSession(), { code: 'profile_locked' }); }
  finally { await client.close(); }
});
test('inline/async tools and sanitized handler errors', async () => {
  const client = new AgentPort('Test');
  try {
    client.registerTool('echo', 'Echo', { type: 'object' }, args => args);
    assert.match(await client.run('go'), /ok/);
    client.registerTool('echo', 'Echo', {}, async args => args);
    assert.match(await client.run('go'), /ok/);
    client.registerTool('echo', 'Echo', {}, () => { throw new Error('secret'); });
    const result = await client.run('go'); assert.match(result, /tool_failed/); assert.doesNotMatch(result, /secret/);
    client.registerTool('echo', 'Echo', {}, () => 'x'.repeat(8 * 1024 * 1024));
    assert.match(await client.run('go'), /tool_failed/);
  } finally { await client.close(); }
});
test('cancellation and oversized requests preserve connection', async () => {
  const client = new AgentPort('Test');
  try {
    await client.getSession();
    await assert.rejects(client.chat('wait', { signal: AbortSignal.timeout(50) }));
    await assert.rejects(client.chat('x'.repeat(8 * 1024 * 1024)), { code: 'message_too_large' });
    assert.equal(await client.chat('after'), 'after');
  } finally { await client.close(); }
});
for (const text of ['bad', 'exit', 'huge']) test(`fails pending request on ${text}`, async () => {
  const client = new AgentPort('Test');
  try { await assert.rejects(client.chat(text), AgentPortError); } finally { await client.close(); }
});
test('close settles active requests', async () => {
  const client = new AgentPort('Test');
  await client.getSession();
  const request = assert.rejects(client.chat('wait'), AgentPortError);
  await new Promise(resolve => setTimeout(resolve, 20));
  await client.close(); await request;
});
test('spawn failure settles initialization and close', async () => {
  childProcess.spawn.mock.mockImplementationOnce((_file, _args, options) => realSpawn(fileURLToPath(new URL('./intentionally-missing-core', import.meta.url)), [], options));
  const client = new AgentPort('Test');
  await assert.rejects(client.getSession(), AgentPortError);
  await client.close();
});
test('pre-aborted requests do not start a child', async () => {
  const client = new AgentPort('Test');
  await assert.rejects(client.chat('hello', { signal: AbortSignal.abort() }));
  await client.close();
});

test('v0.3 configuration, memory and strict approval', async () => {
  const client = new AgentPort('Test');
  try {
    assert.deepEqual(await client.configure({ provider: 'chatgpt' }), { provider: 'chatgpt', tools: [] });
    assert.deepEqual(await client.listTools(), []);
    await client.remember('sample', 'stored');
    assert.equal(await client.recall('sample'), 'stored');
    await client.forget('sample');
    assert.equal(await client.callTool('sample.echo', {}), 'false');
    client.onApproval(async p => p.server === 'sample');
    assert.equal(await client.callTool('sample.echo', {}), 'true');
    client.onApproval(() => 1);
    assert.equal(await client.callTool('sample.echo', {}), 'false');
    client.onApproval(() => { throw new Error('secret'); });
    assert.equal(await client.callTool('sample.echo', {}), 'false');
    assert.equal(await client.chat('memory', { memoryKeys: ['sample'] }), 'memory');
  } finally { await client.close(); }
});

test('agent progress drains on error, preserves recovery, lifecycle methods', async () => {
  const client = new AgentPort('Test');
  const events = [];
  client.onEvent(async e => { await new Promise(resolve => setTimeout(resolve, 1)); events.push(e.seq); });
  try {
    await assert.rejects(client.run('agent-test', { maxToolRounds: 20, maxToolCalls: 64, persist: true }), e => e.code === 'paused' && e.data.runId === 'r1' && e.data.resumable);
    assert.deepEqual(events, [1, 2, 3]);
    await assert.rejects(client.resume('r1'), { code: 'paused' });
    assert.deepEqual(events, [1, 2, 3, 1, 2, 3]);
    for (const method of ['pause', 'cancel', 'getRun', 'deleteRun']) assert.deepEqual(await client[method]('r1'), { runId: 'r1' });
    assert.deepEqual(await client.listRuns(), []);
    assert.deepEqual((await client.resolveRun('r1', 'c1', { receipt: 1 })).result, { receipt: 1 });
  } finally { await client.close(); }
});

test('an event callback can await another agent request without waiting on itself', { timeout: 5000 }, async t => {
  const client = new AgentPort('Test');
  t.after(() => client.close());
  const order = [];
  let nested = false;
  client.onEvent(async event => {
    order.push(event.requestId);
    if (!nested && event.seq === 3) {
      nested = true;
      await assert.rejects(client.resume('r1'), { code: 'paused' });
      order.push('settled');
    }
  });
  try {
    await assert.rejects(client.run('agent-test'), { code: 'paused' });
    assert.equal(order.length, 7);
    assert.equal(order.at(-1), 'settled');
    assert.notEqual(order[0], order[3]);
  } finally { await client.close(); }
});

 test('reasoning effort explicit, omitted, legacy and resume overrides', async () => {
  for (const profile of ['default', 'legacy', 'disabled']) {
    const client = new AgentPort('Test', { profile });
    try {
      const models = await client.listModels();
      assert.deepEqual(models[0].reasoningEfforts, ['low', 'high']);
      assert.equal(models[0].defaultReasoningEffort, 'low');
      assert.equal(models[1].reasoningEfforts, undefined);
      for (const method of ['chat', 'run']) {
        if (profile !== 'default') await assert.rejects(client[method]('effort-echo', { model: 'fake', reasoningEffort: 'high' }), { code: 'unsupported_reasoning_effort' });
        else assert.equal(JSON.parse(await client[method]('effort-echo', { model: 'fake', reasoningEffort: 'high' })).reasoningEffort, 'high');
        assert.equal(Object.hasOwn(JSON.parse(await client[method]('effort-echo')), 'reasoningEffort'), false);
        await assert.rejects(client[method]('effort-echo', { reasoningEffort: 'high' }), { code: 'invalid_params' });
      }
      for (const options of [{ model: 'fake' }, { reasoningEffort: 'high' }, { model: undefined }]) await assert.rejects(client.resume('r1', options), { code: 'invalid_params' });
    } finally { await client.close(); }
  }
});

test('long run budgets and legacy rejection', async () => {
  const client = new AgentPort('Test'); const legacy = new AgentPort('Test', { profile: 'legacy' });
  try {
    for (const reasoningEffort of ['ultra']) {
      const p = JSON.parse(await client.run('effort-echo', { model: 'fake', reasoningEffort, timeoutMs: 86400000, modelTimeoutMs: 86400000, maxToolRounds: 512, maxToolCalls: 512, maxStagnantRounds: 0 }));
      assert.equal(p.maxStagnantRounds, 0); assert.equal(p.reasoningEffort, reasoningEffort);
    }
    for (const options of [{ timeoutMs: 86400001 }, { modelTimeoutMs: 0 }, { maxToolCalls: 513 }, { maxStagnantRounds: -1 }]) await assert.rejects(client.run('effort-echo', options), { code: 'invalid_params' });
    for (const options of [{ modelTimeoutMs: 1 }, { maxStagnantRounds: 0 }, { timeoutMs: 86400000 }, { maxToolRounds: 512 }]) await assert.rejects(legacy.run('effort-echo', options), { code: 'unsupported' });
  } finally { await client.close(); await legacy.close(); }
});

test('Persistent is deferred and rejected before dispatch', async () => {
  for (const profile of ['default', 'legacy']) {
    const client = new AgentPort('Test', { profile });
    try {
      for (const method of ['chat', 'run']) await assert.rejects(client[method]('effort-echo', { model: 'fake', reasoningEffort: 'persistent' }), { code: 'unsupported_reasoning_effort' });
    } finally { await client.close(); }
  }
});

 test('token options and legacy feature guards', async () => {
  const client = new AgentPort('Test'); const legacy = new AgentPort('Test', {profile: 'legacy'});
  try {
    assert.equal(await client.getUsage(), null);
    for (const method of ['saveChat', 'restoreChat', 'deleteChat']) assert.equal(await client[method]('saved'), null);
    assert.deepEqual(await client.listChats(), [{chatId: 'saved', updatedAtMs: 123, turns: 2}]);
    for (const method of ['chat', 'run']) {
      const p = JSON.parse(await client[method]('effort-echo', {maxTokens: 1000000000, contextWindowTokens: 256, autoCompact: false}));
      assert.equal(p.maxTokens, 1000000000); assert.equal(p.autoCompact, false);
      for (const options of [{maxTokens: 0}, {maxTokens: 1000000001}, {maxTokens: true}, {contextWindowTokens: 255}, {contextWindowTokens: 100000001}, {autoCompact: 1}]) await assert.rejects(client[method]('effort-echo', options), {code: 'invalid_params'});
      await assert.rejects(legacy[method]('x', {autoCompact: false}), {code: 'unsupported_token_usage'});
    }
    await assert.rejects(legacy.resume('r1', {maxTokens: 1}), {code: 'unsupported_token_usage'});
    await assert.rejects(legacy.getUsage(), {code: 'unsupported_token_usage'});
    for (const method of ['saveChat', 'restoreChat', 'deleteChat']) { await assert.rejects(client[method]('bad/id'), {code: 'invalid_params'}); await assert.rejects(client[method]('saved\n'), {code: 'invalid_params'}); await assert.rejects(legacy[method]('valid-id'), {code: 'unsupported_chat_storage'}); }
    await assert.rejects(legacy.listChats(), {code: 'unsupported_chat_storage'});
  } finally { await client.close(); await legacy.close(); }
});


test('team plans forward unchanged only on run and fail locally on legacy cores', async () => {
  const client = new AgentPort('Test'); const legacy = new AgentPort('Test', {profile: 'legacy'});
  const team = {stages: [[{name: 'analyst', instructions: 'Analyze', model: 'child-model', reasoningEffort: 'high'}, {name: 'critic', instructions: 'Find risks'}], [{name: 'reviewer', instructions: 'Review earlier outputs'}]]};
  try {
    const p = JSON.parse(await client.run('effort-echo', {model: 'fake', team, persist: true}));
    assert.deepEqual(p.team, team); assert.equal(p.persist, true);
    assert.equal(Object.hasOwn(JSON.parse(await client.run('effort-echo')), 'team'), false);
    await assert.rejects(legacy.run('effort-echo', {team}), {code: 'unsupported_agent_teams'});
    assert.equal(Object.hasOwn(JSON.parse(await legacy.run('effort-echo')), 'team'), false);
    await assert.rejects(client.chat('effort-echo', {team}), {code: 'invalid_params'});
    await assert.rejects(client.resume('r1', {team}), {code: 'invalid_params'});
  } finally { await client.close(); await legacy.close(); }
});


test('vision, search and session requests preserve structured data, streaming and tool handlers', async () => {
  const client = new AgentPort('Test'); const legacy = new AgentPort('Test', {profile: 'legacy'});
  const image = Buffer.from([137,80,78,71,13,10,26,10]); const seen = [], events = [];
  try {
    const result = await client.inspectImage({image, text:'describe', detail:'high', onText:d => seen.push(d), maxTokens:50});
    assert.equal(result.image, image.toString('base64')); assert.equal(result.mimeType, 'image/png');
    assert.equal((await client.searchWeb('research')).webSearch, 'required');
    assert.equal((await client.searchWeb('research')).sources[0].url, 'https://example.com');
    const session = await client.createAgentSession('test'); assert.equal(session.persist, false); assert.deepEqual(session.allowedTools, []);
    assert.deepEqual(await client.listAgentSessions(), []);
    for (const method of ['getAgentSession', 'openAgentSession', 'closeAgentSession', 'deleteAgentSession']) assert.equal((await client[method]('s1')).sessionId, 's1');
    assert.equal((await client.updateAgentSession('s1', 4, {summary:'safe'})).expectedRevision, 4);
    client.onEvent(e => events.push(e)); client.registerTool('echo', 'Echo', {type:'object'}, p => p.value);
    const turn = await client.sendAgentTurn('s1', 't1', 4, 'test', {observations:['note']});
    assert.equal(turn.webSearch, 'off'); assert.equal(turn.tools[0].name, 'echo');
    assert.equal(JSON.parse(await client.sendAgentTurn('s1','t2',4,'tool-test')), 'ok');
    assert.equal((await client.resumeAgentTurn('s1','t1',{maxTokens:50})).maxTokens,50);
    for (const method of ['cancelAgentTurn','pauseAgentTurn','getAgentTurn']) assert.equal((await client[method]('s1','t1')).turnId,'t1');
    assert.deepEqual((await client.resolveAgentTurn('s1','t1','c1',{ok:true})).result,{ok:true});
    assert.ok(seen.includes('new-text')); assert.ok(events.length);
    assert.throws(() => client.resumeAgentTurn('s1','t1',{model:'changed'}), {code:'invalid_params'});
    assert.throws(() => client.updateAgentSession('s1',4,{model:'changed'}), {code:'invalid_params'});
    await assert.rejects(client.inspectImage({image:Buffer.from('GIF89a'),text:'x'}), {code:'invalid_params'});
    await assert.rejects(client.inspectImage({image:Buffer.alloc(2*1024*1024+1),text:'x'}), {code:'invalid_params'});
    await assert.rejects(client.inspectImage({image,text:'x'.repeat(8*1024*1024)}), {code:'message_too_large'});
    await assert.rejects(legacy.inspectImage({image,text:'x'}), {code:'unsupported_vision'});
    await assert.rejects(legacy.searchWeb('x'), {code:'unsupported_web_search'});
    await assert.rejects(legacy.createAgentSession('x'), {code:'unsupported_agent_sessions'});
    const controller = new AbortController(); const waiting = client.searchWeb('wait',{signal:controller.signal}); setTimeout(()=>controller.abort(),30);
    await assert.rejects(waiting, {name:'AbortError'}); assert.equal((await client.searchWeb('next')).text,'next');
  } finally {await client.close(); await legacy.close();}
});

test('session search and exact boolean capability guards fail closed', async () => {
  const noSearch = new AgentPort('Test', {profile:'no-search'}), truthy = new AgentPort('Test', {profile:'truthy'});
  try {
    assert.equal((await noSearch.sendAgentTurn('s1','t1',0,'safe')).webSearch,'off');
    await assert.rejects(noSearch.sendAgentTurn('s1','t1',0,'safe',{webSearch:'required'}),{code:'unsupported_web_search'});
    await assert.rejects(truthy.inspectImage({image:Buffer.from([255,216,255]),text:'safe'}),{code:'unsupported_vision'});
    const session = await noSearch.createAgentSession('persist',{persist:true,allowedTools:['local.read_status']});
    assert.equal(session.persist,true); assert.deepEqual(session.allowedTools,['local.read_status']);
  } finally {await noSearch.close(); await truthy.close();}
});

test('terminal frames drop stale work while accepted events drain; cancellation drops queued events; isolated events need no tools', async()=>{
 for(const mode of ['terminal','cancel','drain-cancel']) {
  const client=new AgentPort('Test'), events=[],texts=[],tools=[],approvals=[];
  let enter,release;const entered=new Promise(r=>enter=r),gate=new Promise(r=>release=r),controller=new AbortController();
  client.onEvent(async e=>{events.push(e.seq);if(e.seq===1){enter();await gate;}});
  client.onApproval(p=>{approvals.push(p);return true;});client.registerTool('echo','Echo',{},p=>{tools.push(p);return null;});
  try {
   const task=client.run('callback-'+(mode==='drain-cancel'?'terminal':mode),{signal:controller.signal,onText:d=>texts.push(d)});
   await entered;await client.getSession();
   if(mode!=='terminal'){controller.abort();await assert.rejects(task,{name:'AbortError'});}
   release();if(mode==='terminal')assert.equal(await task,'done');
   await client.getSession();assert.deepEqual(events,mode==='terminal'?[1,2]:[1]);assert.deepEqual([texts,tools,approvals],[[],[],[]]);
  }finally{release();await client.close();}
 }
 const isolated=new AgentPort('Test');const seen=[];isolated.onEvent(e=>seen.push(e.seq));
 try{await isolated.searchWeb('callback-terminal');assert.deepEqual(seen,[1,2]);}finally{await isolated.close();}
});
