from pathlib import Path
import asyncio, sys, uuid
sys.path.insert(0,sys.argv[2])
from agentport import AgentPort, AgentPortError
async def check():
    async with AgentPort("AgentPort SDK compatibility",profile="compat-"+uuid.uuid4().hex,_command=[sys.argv[3]]) as c:
        assert (await c.get_session())['state']=='signed-out'
        try: await c.list_models()
        except AgentPortError as e: assert e.code=='reauth_required', e.code
        else: raise AssertionError('no auth barrier')
        try: await c.run('offline',team={'stages':[[{'name':'tester','instructions':'Report'}]]},model='offline',max_context_bytes=1)
        except AgentPortError as e:
            assert e.code=='budget' and e.data['reason']=='context_limit',e.code
            rid=e.data['runId']
            assert (await c.get_run(rid))['team']['stages'][0][0]['name']=='tester'
            await c.delete_run(rid)
        else: raise AssertionError('ordinary team preflight missing')
        if sys.argv[4]=='new':
            try: await c.search_web('unavailable')
            except AgentPortError as e: assert e.code=='unsupported_web_search',e.code
            else: raise AssertionError('legacy search accepted')
            for call,code in [(c.get_activity(),"unsupported_activity"),(c.inspect_image(bytes([255,216,255]),"unavailable"),"unsupported_vision"),(c.create_agent_session("private"),"unsupported_agent_sessions")]:
                try: await call
                except AgentPortError as e: assert e.code==code
                else: raise AssertionError(code)
            assert (await c.get_session())['state']=='signed-out'
        await c.clear()
asyncio.run(check())