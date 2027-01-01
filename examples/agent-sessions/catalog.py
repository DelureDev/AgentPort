"""Synthetic catalog example: offline by default. See README before --live."""
import argparse
import asyncio
import html
import json
import re
from pathlib import Path
import sys
from urllib.parse import urlsplit
from uuid import uuid4
from agentport import AgentPort, AgentPortError

APP = 'AgentPortSessionsExample'
IDENTITY = 'synthetic-catalog-v1'
SCHEMA = {'type': 'object', 'properties': {}, 'additionalProperties': False}


def read_catalog(_):
    return {'item': 'synthetic-pencil', 'stock': 17}


def terminal_text(text):
    return re.sub(r'[\x00-\x1f\x7f-\x9f]', '�', text)


def inline_citations(result):
    """Return escaped HTML, never open URLs. Provider indices are UTF-16."""
    raw = result['text'].encode('utf-16-le')
    cursor, parts = 0, []
    for c in sorted(result.get('citations', []), key=lambda c: c['startIndex']):
        start, end, url = c['startIndex'], c['endIndex'], c['url']
        if type(start) is not int or type(end) is not int or not cursor <= start < end <= len(raw) // 2:
            continue
        try:
            parsed = urlsplit(url)
            if parsed.scheme not in ('http', 'https') or not parsed.netloc or any(ord(ch) < 32 for ch in url):
                continue
            before = raw[cursor*2:start*2].decode('utf-16-le')
            label = raw[start*2:end*2].decode('utf-16-le')
        except (ValueError, UnicodeError):
            continue
        parts.extend([html.escape(before), '<a href="' + html.escape(url, quote=True) + '" rel="noreferrer">' + html.escape(label) + '</a>'])
        cursor = end
    parts.append(html.escape(raw[cursor*2:].decode('utf-16-le')))
    return ''.join(parts)


async def run(client, image, model, state):
    """Caller supplies either an authenticated SDK client or the offline fixture."""
    client.register_tool('read_catalog', 'Read fixed synthetic catalog stock', SCHEMA, read_catalog)
    client.on_approval(lambda p: p['name'] == 'local.read_catalog' and p['arguments'] == {})
    await client.configure({'permissions': {'local.read_catalog': 'ask'}})
    visual = await client.inspect_image(image, 'Describe this explicitly selected image.', model=model)
    research = await client.search_web('Find the public Python documentation for dictionaries.', model=model, web_search='required')
    print(terminal_text(inline_citations(research)))
    session = await client.create_agent_session('Synthetic catalog', model=model, persist=True, allowed_tools=['local.read_catalog'])
    state.update(sessionId=session['sessionId'], turnId=uuid4().hex)
    # Persist IDs before submission. Never blindly repeat a possibly completed turn.
    if state.get('file'):
        with Path(state['file']).open('x', encoding='utf8') as target:
            json.dump({k:v for k,v in state.items() if k != 'file'}, target)
    result = await client.send_agent_turn(session['sessionId'], state['turnId'], session['revision'], 'Read catalog stock and explain it alongside the observations.', observations=[visual['text'], research['text']], web_search='required', tool_identity=IDENTITY, max_tool_calls=8, max_tool_rounds=4, max_tokens=12000)
    print(terminal_text(inline_citations(result)))
    await client.close_agent_session(session['sessionId'])


class Fixture:
    """Protocol-shaped fixture, not evidence of model or native Core behavior."""
    def register_tool(self, name, description, schema, handler): self.handler = handler
    def on_approval(self, handler): self.approve = handler
    async def configure(self, config):
        assert config == {'permissions': {'local.read_catalog': 'ask'}}
    async def inspect_image(self, image, text, **kw): return {'text':'Synthetic screenshot observation: pencil selected.'}
    async def search_web(self, text, **kw):
        assert kw['web_search'] == 'required'
        return {'text':'Python <docs>', 'citations':[{'url':'https://docs.python.org/3/library/stdtypes.html', 'startIndex':7, 'endIndex':13}]}
    async def create_agent_session(self, name, **kw):
        assert kw['persist'] and kw['allowed_tools'] == ['local.read_catalog']
        return {'sessionId':'fixture-session', 'revision':0}
    async def send_agent_turn(self, sid, tid, revision, text, **kw):
        assert len(kw['observations']) == 2 and kw['tool_identity'] == IDENTITY
        assert self.approve({'name':'local.read_catalog','arguments':{}})
        assert not self.approve({'name':'local.delete_catalog','arguments':{}})
        assert self.handler({})['stock'] == 17
        return {'text':'Synthetic catalog: 17 pencils.', 'citations':[]}
    async def close_agent_session(self, sid): pass


async def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--live', action='store_true')
    parser.add_argument('--reopen', action='store_true')
    parser.add_argument('--profile')
    parser.add_argument('--model')
    parser.add_argument('--image', type=Path)
    parser.add_argument('--state', default='agentport-session-state.json')
    args = parser.parse_args()
    if not args.live:
        print('OFFLINE fixture: no login, Core process or inference.')
        async with AgentPort(APP) as sdk:
            try: await sdk.inspect_image(b'GIF89a', 'invalid fixture')
            except AgentPortError as error: assert error.code == 'invalid_params'
            else: raise AssertionError('Expected image format guard')
        assert terminal_text('\x1b]0;title\x07\x9b') == '�]0;title��'
        await run(Fixture(), b'synthetic fixture', 'fixture', {})
        assert '&lt;docs&gt;</a>' in inline_citations(await Fixture().search_web('', web_search='required'))
        assert '<a ' not in inline_citations({'text':'<unsafe>', 'citations':[{'url':'javascript:alert(1)','startIndex':0,'endIndex':8}]})
        return
    if not args.profile or (not args.reopen and (not args.model or not args.image)):
        parser.error('--live needs --profile and, for new work, --model and --image')
    print('LIVE: uses your existing ChatGPT sign-in for app ' + APP + '. New work sends the selected image, prompts, observations and synthetic tool output to the provider. At least three model operations plus tool follow-ups; hosted search and extra credits may consume plan allowance. Reopen only inspects local session/turn state. No automatic login or retries.')
    if not sys.stdin.isatty() or input('Type LIVE to continue: ') != 'LIVE':
        print('Declined. No SDK requests made.'); return
    async with AgentPort(APP, profile=args.profile) as client:
        if (await client.get_session())['state'] != 'connected':
            raise RuntimeError('Sign in separately with this exact app/profile first.')
        if args.reopen:
            saved = json.loads(Path(args.state).read_text(encoding='utf8'))
            if saved['app'] != APP or saved['profile'] != args.profile: raise RuntimeError('State/profile mismatch')
            session = await client.open_agent_session(saved['sessionId'])
            turn = await client.get_agent_turn(saved['sessionId'], saved['turnId'])
            print('Reopened revision:', session['revision'], 'turn status:', turn['status'])
            print('Inspect recovery instructions before explicit resume; no turn was resubmitted.')
        else:
            if Path(args.state).exists(): raise RuntimeError('State exists; use --reopen or choose a new state file.')
            with args.image.open('rb') as source: image = source.read(2*1024*1024+1)
            await run(client, image, args.model, {'app':APP,'profile':args.profile,'file':args.state})

if __name__ == '__main__':
    try: asyncio.run(main())
    except (AgentPortError, RuntimeError) as error:
        print(error.code if isinstance(error, AgentPortError) else str(error)); raise SystemExit(1)
