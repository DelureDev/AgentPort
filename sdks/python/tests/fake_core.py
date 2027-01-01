import json, sys
for line in sys.stdin:
    f = json.loads(line)
    method = f.get('method')
    if method is None: continue
    if method == 'cancel':
        for kind, params in [('event',{'seq':3,'type':'late'}),('text',{'delta':'late'}),('tool',{'name':'echo','arguments':{}}),('approve',{'server':'local','name':'echo','provider':'chatgpt','arguments':{}})]:
            print(json.dumps({'jsonrpc':'2.0','id':'cancel-'+kind,'method':kind,'params':{'requestId':f['params']['id'],**params}}), flush=True)
        continue
    if method == 'chat' and f['params'].get('text') == 'callback-text':
        for delta in ('a','b'):
            print(json.dumps({'jsonrpc':'2.0','method':'text','params':{'requestId':f['id'],'delta':delta}}), flush=True)
        print(json.dumps({'jsonrpc':'2.0','id':f['id'],'result':'done'}), flush=True)
        continue
    if method in ('run', 'searchWeb') and f['params'].get('text', '').startswith('callback-'):
        for seq in (1, 2):
            print(json.dumps({'jsonrpc':'2.0','method':'event','params':{'requestId':f['id'],'seq':seq,'type':'test'}}), flush=True)
        if f['params']['text'] == 'callback-terminal':
            print(json.dumps({'jsonrpc':'2.0','id':f['id'],'result':'done'}), flush=True)
        else: continue
        for method, params in [('event',{'seq':3,'type':'late'}),('text',{'delta':'late'}),('tool',{'name':'echo','arguments':{}}),('approve',{'server':'local','name':'echo','provider':'chatgpt','arguments':{}})]:
            print(json.dumps({'jsonrpc':'2.0','id':'late-'+method,'method':method,'params':{'requestId':f['id'],**params}}), flush=True)
        continue
    if method == 'initialize': result = {'protocol': 1, 'version': '0.8.0' if f['params'].get('profile') == 'v080' else '0.8.1', **({} if f['params'].get('profile') == 'legacy' else {'capabilities': {'vision': 1 if f['params'].get('profile') == 'truthy' else True, 'webSearch': f['params'].get('profile') != 'no-search', 'agentSessions': True, 'agentTeams': True, **({} if f['params'].get('profile') == 'v080' else {'agentTeamControls': True}), 'tokenUsage': True, 'chatStorage': True, 'longRuns': f['params'].get('profile') != 'effort-only', 'ultra': f['params'].get('profile') != 'effort-only', 'reasoningEffort': f['params'].get('profile') != 'disabled'}})}
    elif method == 'inspectImage' or method == 'searchWeb' or method.endswith(('AgentSession', 'AgentSessions', 'AgentTurn')):
        result = f['params']
        if method == 'listAgentSessions': result = []
        if method in ('inspectImage', 'searchWeb', 'sendAgentTurn', 'resumeAgentTurn'):
            if result.get('text') == 'wait': continue
            print(json.dumps({'jsonrpc':'2.0','method':'text','params':{'requestId':f['id'],'delta':'new-text'}}), flush=True)
            if method == 'searchWeb':
                for seq, stage in enumerate(('started', 'failed' if result['text'] == 'error' else 'completed'), 1):
                    print(json.dumps({'jsonrpc':'2.0','method':'event','params':{'requestId':f['id'],'searchId':'ws','seq':seq,'type':'web_search.'+stage}}), flush=True)
                if result['text'] == 'error':
                    print(json.dumps({'jsonrpc':'2.0','id':f['id'],'error':{'code':-32000,'data':{'code':'search_unconfirmed'}}}), flush=True)
                    continue
            if method in ('sendAgentTurn', 'resumeAgentTurn'):
                print(json.dumps({'jsonrpc':'2.0','method':'event','params':{'requestId':f['id'],'sessionId':'s1','turnId':'t1','seq':1,'type':'turn.started'}}), flush=True)
                if result.get('text') == 'tool-test':
                    print(json.dumps({'jsonrpc':'2.0','id':'tool-new','method':'tool','params':{'requestId':f['id'],'name':'echo','arguments':{'value':'ok'}}}), flush=True)
                    result['toolResult'] = json.loads(sys.stdin.readline()).get('result')
            result.update({'sources': [{'url':'https://example.com'}], 'searchPerformed': method == 'searchWeb'})
    elif method in ('chat', 'run') and f['params']['text'] == 'effort-echo': result = json.dumps(f['params'])
    elif method in ('getSession', 'signOut', 'signIn'): result = {'state': 'signed-out'}
    elif method == 'listModels': result = [{'slug': 'fake', 'display_name': 'Fake', 'reasoningEfforts': ['low', 'high'], 'defaultReasoningEffort': 'low'}, {'slug': 'plain', 'display_name': 'Plain'}]
    elif method == 'configure': result = {'provider': f['params'].get('provider', 'chatgpt'), 'tools': []}
    elif method == 'getUsage': result = None
    elif method in ('saveChat', 'restoreChat', 'deleteChat'): result = None
    elif method == 'listChats': result = [{'chatId': 'saved', 'updatedAtMs': 123, 'turns': 2}]
    elif method == 'listTools': result = []
    elif method == 'remember': result = None
    elif method == 'recall': result = 'stored'
    elif method == 'callTool':
        print(json.dumps({'jsonrpc':'2.0','id':'approve-1','method':'approve','params':{'requestId':f['id'],'server':'sample','name':f['params']['name'],'arguments':f['params']['arguments'],'provider':'chatgpt','callId':'member-call-1','agent':'analyst'}}), flush=True)
        result = json.loads(sys.stdin.readline())['result']
    elif method == 'resumeRun' or (method == 'run' and f['params']['text'] == 'agent-test'):
        for seq in range(1, 4):
            print(json.dumps({'jsonrpc':'2.0','method':'event','params':{'requestId':f['id'],'runId':'r1','seq':seq,'type':'run.started' if seq == 1 else 'run.failed'}}), flush=True)
        print(json.dumps({'jsonrpc':'2.0','id':f['id'],'error':{'code':-32000,'data':{'code':'paused','runId':'r1','resumable':True,'recovery':'resume'}}}), flush=True)
        continue
    elif method in ('getRun', 'pauseRun', 'cancelRun', 'deleteRun', 'resolveRun'): result = f['params']
    elif method == 'listRuns': result = []
    elif method == 'run':
        print(json.dumps({'jsonrpc':'2.0','id':'tool-1','method':'tool','params':{'requestId':f['id'],'name':'echo','arguments':{'value':'ok'},'callId':'one','round':1}}), flush=True)
        response = json.loads(sys.stdin.readline())
        result = json.dumps(response.get('result', response.get('error')))
    elif method == 'chat':
        if f['params']['text'] == 'wait': continue
        if f['params']['text'] == 'exit': sys.exit(0)
        if f['params']['text'] == 'malformed': print('oops', flush=True); continue
        for delta in ('abc' if f['params']['text'] == 'ordered' else ['hello']):
            print(json.dumps({'jsonrpc':'2.0','method':'text','params':{'requestId':f['id'],'delta':delta}}), flush=True)
        result = f['params']['text']
    elif method == 'cancel': continue
    else: result = None
    print(json.dumps({'jsonrpc':'2.0','id':f['id'],'result':result}), flush=True)
