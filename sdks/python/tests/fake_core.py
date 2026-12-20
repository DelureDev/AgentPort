import json, sys
for line in sys.stdin:
    f = json.loads(line)
    method = f.get('method')
    if method == 'initialize': result = {'protocol': 1, 'version': '0.3.1'}
    elif method in ('getSession', 'signOut', 'signIn'): result = {'state': 'signed-out'}
    elif method == 'listModels': result = [{'slug': 'fake', 'display_name': 'Fake'}]
    elif method == 'configure': result = {'provider': f['params'].get('provider', 'chatgpt'), 'tools': []}
    elif method == 'listTools': result = []
    elif method == 'remember': result = None
    elif method == 'recall': result = 'stored'
    elif method == 'callTool':
        print(json.dumps({'jsonrpc':'2.0','id':'approve-1','method':'approve','params':{'requestId':f['id'],'server':'sample','name':f['params']['name'],'arguments':f['params']['arguments'],'provider':'chatgpt'}}), flush=True)
        result = json.loads(sys.stdin.readline())['result']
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
