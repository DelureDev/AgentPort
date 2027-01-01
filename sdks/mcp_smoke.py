"""Installed SDK MCP smoke checks. All fixtures and logs live in verifier temp root."""
import json
from pathlib import Path
import subprocess
import sys
import uuid


_SERVER = r'''
import json, re, sys
from pathlib import Path
log = Path(sys.argv[1])
for line in sys.stdin:
    frame = json.loads(line)
    method = frame.get('method')
    if 'id' not in frame:
        continue
    if method == 'initialize':
        result = {'protocolVersion':'2025-11-25','capabilities':{'tools':{}},'serverInfo':{'name':'synthetic-fixture','version':'1'}}
    elif method == 'ping':
        result = {}
    elif method == 'tools/list':
        result = {'tools':[{'name':'echo','description':'Echo synthetic text','inputSchema':{'type':'object','properties':{'value':{'type':'string'}},'required':['value']}}]}
    elif method == 'tools/call':
        with log.open('a', encoding='utf-8') as output:
            value = frame['params']['arguments']['value']
            output.write((value if re.fullmatch(r'new-[0-9]{1,4}', value) else 'invoked') + '\n')
        if frame['params']['arguments']['value'] == 'lost':
            sys.exit(0)  # Side effect recorded, no JSON-RPC reply.
        result = {'content':[{'type':'text','text':frame['params']['arguments']['value']}]}
    else:
        print(json.dumps({'jsonrpc':'2.0','id':frame['id'],'error':{'code':-32601,'message':'Method not found'}}), flush=True)
        continue
    print(json.dumps({'jsonrpc':'2.0','id':frame['id'],'result':result}), flush=True)
'''


def check_dispatches(log, cycles):
    # The first explicit approval and each new request are the only allowed effects.
    expected = ['invoked'] + [f'new-{i}' for i in range(cycles)]
    if log.read_text(encoding='utf-8').splitlines() != expected:
        raise AssertionError('missing, duplicate or stale MCP dispatch')


def run_smoke(root, env, python, node, dotnet, js, cs, *, stress=False):
    cycles = 100 if stress else 1
    root, js, cs = Path(root), Path(js), Path(cs)
    fixture = root / 'mcp-fixture.py'
    fixture.write_text(_SERVER, encoding='utf-8')

    def prepare(language):
        log = root / f'mcp-{language}.log'
        config = root / f'mcp-{language}.json'
        config.write_text(json.dumps({'memory': False, 'mcpServers': {
            'fixture': {'command': str(Path(sys.executable).resolve()),
                        'args': ['-I', str(fixture.resolve()), str(log.resolve())]}}}), encoding='utf-8')
        return log, config

    def run(command, cwd, log):
        subprocess.run([str(x) for x in command], cwd=cwd, env=env, check=True, timeout=180)
        check_dispatches(log, cycles)

    log, config = prepare('python')
    script = root / 'mcp-check.py'
    script.write_text('''import asyncio, sys
from agentport import AgentPort, AgentPortError
async def main():
    async with AgentPort('Synthetic MCP check', profile=PROFILE) as client:
        await client.configure_file(CONFIG)
        tools = await client.list_tools()
        assert any(t['name'] == 'fixture.echo' and t['permission'] == 'ask' for t in tools)
        try: await client.call_tool('fixture.echo', {'value':'ok'})
        except AgentPortError as error: assert error.code == 'permission_denied'
        else: raise AssertionError('missing handler must deny')
        assert await client.get_activity() == {'status':'idle'}
        seen = []
        async def approve(p):
            assert await client.get_activity() == {'status':'busy','requestId':p['requestId']}
            seen.append(p)
            return p['server'] == 'fixture' and p['arguments'] == {'value':'ok'}
        client.on_approval(approve)
        result = await client.call_tool('fixture.echo', {'value':'ok'})
        assert result == {'content':[{'type':'text','text':'ok'}]}
        assert len(seen) == 1
        assert await client.get_activity() == {'status':'idle'}
        # Release the old positive decision during a new refusal. Only the third call may run.
        for i in range(int(sys.argv[1])):
            ready, release, returned = asyncio.Event(), asyncio.Event(), asyncio.Event()
            seen.clear()
            async def decide(p):
                seen.append(p['arguments']['value'])
                if p['server'] != 'fixture': return False
                if seen[-1] == f'old-{i}':
                    ready.set()
                    await release.wait()
                    returned.set()
                    return True
                if p['arguments'] == {'value':f'deny-{i}'}:
                    release.set()
                    await asyncio.wait_for(returned.wait(), 10)
                    return False
                return p['arguments'] == {'value':f'new-{i}'}
            client.on_approval(decide)
            old = asyncio.create_task(client.call_tool('fixture.echo', {'value':f'old-{i}'}))
            await asyncio.wait_for(ready.wait(), 10)
            old.cancel()
            try: await asyncio.wait_for(old, 10)
            except asyncio.CancelledError: pass
            else: raise AssertionError('cancelled call succeeded')
            async with asyncio.timeout(10):
                while (await client.get_activity())['status'] != 'idle':
                    await asyncio.sleep(.001)
            try: await client.call_tool('fixture.echo', {'value':f'deny-{i}'})
            except AgentPortError as error: assert error.code == 'permission_denied'
            else: raise AssertionError('stale consent overrode fresh refusal')
            assert returned.is_set()
            fresh = await client.call_tool('fixture.echo', {'value':f'new-{i}'})
            assert fresh['content'][0]['text'] == f'new-{i}'
            assert seen == [f'old-{i}', f'deny-{i}', f'new-{i}']
            assert await client.get_activity() == {'status':'idle'}
asyncio.run(main())
print('PASS installed Python MCP smoke')
'''.replace('PROFILE', repr('mcp-smoke-' + uuid.uuid4().hex)).replace('CONFIG', repr(str(config))), encoding='utf-8')
    run([python, '-I', script, cycles], root, log)

    log, config = prepare('javascript')
    script = js / 'mcp-check.mjs'
    script.write_text('''import assert from 'node:assert/strict';
import { AgentPort, AgentPortError } from '@agentport/connector';
const client = new AgentPort('Synthetic MCP check', { profile: PROFILE });
try {
  await client.configureFile(CONFIG);
  assert.ok((await client.listTools()).some(t => t.name === 'fixture.echo' && t.permission === 'ask'));
  await assert.rejects(client.callTool('fixture.echo', { value: 'ok' }), error => error instanceof AgentPortError && error.code === 'permission_denied');
  assert.deepEqual(await client.getActivity(), { status: 'idle' });
  const seen = [];
  client.onApproval(async p => {
    assert.deepEqual(await client.getActivity(), { status: 'busy', requestId: p.requestId });
    seen.push(p);
    return p.server === 'fixture' && p.arguments.value === 'ok';
  });
  assert.deepEqual(await client.callTool('fixture.echo', { value: 'ok' }), { content: [{ type: 'text', text: 'ok' }] });
  assert.equal(seen.length, 1);
  assert.deepEqual(await client.getActivity(), { status: 'idle' });
  for (let i = 0; i < Number(process.argv[2]); ++i) {
    const ready = Promise.withResolvers(), release = Promise.withResolvers(), returned = Promise.withResolvers();
    const previous = 'old-' + i, denied = 'deny-' + i, next = 'new-' + i;
    seen.length = 0;
    client.onApproval(async p => {
      seen.push(p.arguments.value);
      if (p.server !== 'fixture') return false;
      if (p.arguments.value === previous) {
        ready.resolve();
        await release.promise;
        returned.resolve();
        return true;
      }
      if (p.arguments.value === denied) {
        release.resolve();
        await returned.promise;
        return false;
      }
      return p.arguments.value === next;
    });
    const ctrl = new AbortController();
    const old = client.callTool('fixture.echo', { value: previous }, { signal: ctrl.signal });
    await ready.promise;
    ctrl.abort();
    await assert.rejects(old, e => e.name === 'AbortError');
    while ((await client.getActivity()).status !== 'idle') await new Promise(resolve => setTimeout(resolve, 1));
    await assert.rejects(client.callTool('fixture.echo', { value: denied }),
      e => e instanceof AgentPortError && e.code === 'permission_denied');
    await returned.promise;
    const fresh = await client.callTool('fixture.echo', { value: next });
    assert.equal(fresh.content[0].text, next);
    assert.deepEqual(seen, [previous, denied, next]);
    assert.deepEqual(await client.getActivity(), { status: 'idle' });
  }
} finally { await client.close(); }
console.log('PASS installed JavaScript MCP smoke');
'''.replace('PROFILE', json.dumps('mcp-smoke-' + uuid.uuid4().hex)).replace('CONFIG', json.dumps(str(config))), encoding='utf-8')
    run([node, script, cycles], js, log)

    log, config = prepare('dotnet')
    program = cs / 'Program.cs'
    previous = program.read_bytes()
    try:
        program.write_text('''using AgentPort;
using System.Text.Json.Nodes;
await using var client = new AgentPortClient("Synthetic MCP check", PROFILE);
await client.ConfigureFileAsync(CONFIG);
var tools = (await client.ListToolsAsync())!.AsArray();
if (!tools.Any(t => t!["name"]!.GetValue<string>() == "fixture.echo" && t["permission"]!.GetValue<string>() == "ask")) throw new Exception("missing fixture tool");
var denied = false;
try { await client.CallToolAsync("fixture.echo", new() { ["value"] = "ok" }); }
catch (AgentPortException error) when (error.Code == "permission_denied") { denied = true; }
if (!denied) throw new Exception("missing handler must deny");
if ((await client.GetActivityAsync())?["status"]?.GetValue<string>() != "idle") throw new Exception("client not idle");
int seen = 0;
client.OnApproval(async (JsonObject p) => {
    var activity = await client.GetActivityAsync();
    if (activity?["status"]?.GetValue<string>() != "busy" || !JsonNode.DeepEquals(activity["requestId"], p["requestId"])) return false;
    seen++;
    return p["server"]!.GetValue<string>() == "fixture" && p["arguments"]!["value"]!.GetValue<string>() == "ok";
});
var result = await client.CallToolAsync("fixture.echo", new() { ["value"] = "ok" });
if (!JsonNode.DeepEquals(result, JsonNode.Parse("{\\"content\\":[{\\"type\\":\\"text\\",\\"text\\":\\"ok\\"}]}")) || seen != 1) throw new Exception("unexpected tool result or approvals");
if ((await client.GetActivityAsync())?["status"]?.GetValue<string>() != "idle") throw new Exception("client still busy");
var timeout = TimeSpan.FromSeconds(10);
for (int i = 0; i < int.Parse(args[0]); ++i) {
    var ready = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
    var release = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
    var returned = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
    var previous = "old-" + i;
    var refusal = "deny-" + i;
    var next = "new-" + i;
    var callbacks = 0;
    client.OnApproval(async (JsonObject p) => {
        Interlocked.Increment(ref callbacks);
        if (p["server"]!.GetValue<string>() != "fixture") return false;
        var value = p["arguments"]!["value"]!.GetValue<string>();
        if (value == previous) {
            ready.SetResult();
            await release.Task.WaitAsync(timeout);
            returned.SetResult();
            return true;
        }
        if (value == refusal) {
            release.SetResult();
            await returned.Task.WaitAsync(timeout);
            return false;
        }
        return value == next;
    });
    using var cancel = new CancellationTokenSource();
    var old = client.CallToolAsync("fixture.echo", new() { ["value"] = previous }, cancel.Token);
    await ready.Task.WaitAsync(timeout);
    cancel.Cancel();
    try { await old.WaitAsync(timeout); throw new Exception("cancelled call succeeded"); }
    catch (OperationCanceledException) when (cancel.IsCancellationRequested) {}
    while ((await client.GetActivityAsync())!["status"]!.GetValue<string>() != "idle") await Task.Delay(1);
    try {
        await client.CallToolAsync("fixture.echo", new() { ["value"] = refusal });
        throw new Exception("stale consent overrode fresh refusal");
    }
    catch (AgentPortException error) when (error.Code == "permission_denied") {}
    await returned.Task.WaitAsync(timeout);
    var fresh = await client.CallToolAsync("fixture.echo", new() { ["value"] = next });
    if (fresh!["content"]![0]!["text"]!.GetValue<string>() != next || callbacks != 3)
        throw new Exception("unexpected tool result or approvals after cancellation");
    if ((await client.GetActivityAsync())!["status"]!.GetValue<string>() != "idle")
        throw new Exception("client still busy after cancellation");
}
Console.WriteLine("PASS installed C# MCP smoke");
'''.replace('PROFILE', json.dumps('mcp-smoke-' + uuid.uuid4().hex)).replace('CONFIG', json.dumps(str(config))), encoding='utf-8')
        run([dotnet, 'run', '--no-restore', '--project', cs / 'Consumer.csproj', '--', cycles], cs, log)
    finally:
        program.write_bytes(previous)
    print(f'PASS late consent, refusal and one fresh effect per SDK per cycle (cycles={cycles})')


def run_reconnect(root, env, python):
    """Interrupt a real stdio child after dispatch. Only an explicit new call may follow."""
    script = root / 'reconnect.py'
    script.write_text('''import asyncio
from pathlib import Path
import sys
import uuid
from agentport import AgentPort, AgentPortError


async def main():
    directory = Path(__file__).parent
    log = directory / "reconnect-calls.log"
    config = {"mcpServers": {"fixture": {
        "command": sys.executable,
        "args": ["-I", str(directory / "mcp-fixture.py"), str(log)]}}}
    seen = []
    async with AgentPort("Synthetic reconnect", profile="smoke-" + uuid.uuid4().hex) as client:
        await client.configure(config)
        def approve(event):
            seen.append(event["arguments"]["value"])
            return event["name"] == "fixture.echo" and seen[-1] in ("lost", "new")
        client.on_approval(approve)
        for value, code in (("lost", "mcp_protocol_error"), ("blocked", "mcp_disconnected")):
            try:
                await client.call_tool("fixture.echo", {"value": value})
            except AgentPortError as error:
                assert error.code == code, error.code
            else:
                raise AssertionError("disconnected call succeeded")
        assert seen == ["lost"]
        assert log.read_text().splitlines() == ["invoked"]
        await client.configure(config)
        assert log.read_text().splitlines() == ["invoked"]
        result = await client.call_tool("fixture.echo", {"value": "new"})
        assert result["content"][0]["text"] == "new"
        assert seen == ["lost", "new"]
    assert log.read_text().splitlines() == ["invoked", "invoked"]


asyncio.run(main())
print("PASS installed stdio disconnect, no replay, fresh approval and rediscovery")
''', encoding='utf-8')
    subprocess.run([python, '-I', script], cwd=root, env=env, check=True, timeout=180)
