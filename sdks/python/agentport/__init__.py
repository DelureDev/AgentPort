"""AgentPort 1.0.0rc1: local, asynchronous desktop AI client."""
import re
import base64
import asyncio
import inspect
from copy import deepcopy
import json
from pathlib import Path

__version__ = '1.0.0rc1'
_LIMIT = 8 * 1024 * 1024

class AgentPortError(Exception):
    def __init__(self, code='core_unavailable', data=None):
        self.data = deepcopy(data) if data is not None else {}

        self.code = code
        super().__init__(code)

class AgentPort:
    def __init__(self, app_name, profile='default', *, _command=None):
        import os
        self._command = _command or [str(Path(__file__).parent / 'bin' / ('agentport-core.exe' if os.name == 'nt' else 'agentport-core'))]
        self._app_name, self._profile = app_name, profile
        self._process = None
        self._pending, self._tools, self._tasks = {}, {}, set()
        self._runs, self._queues = {}, {}
        self._next_id = 0
        self._start_lock, self._write_lock = asyncio.Lock(), asyncio.Lock()
        self._closed = False
        self._reasoning_effort_supported = False
        self._capabilities = {}
        self._core_version = None
        self._on_text = None
        self._on_event = None
        self._event_queues = {}
        self._activity = {}
        self._approval = None
        self._approvals = {}

    def on_approval(self, handler):
        self._approval = handler
        return self

    def on_event(self, handler):
        self._on_event = handler
        return self

    def on_text(self, handler):
        self._on_text = handler
        return self

    def register_tool(self, name, description, parameters, handler):
        if not isinstance(parameters, dict):
            raise TypeError('parameters must be a JSON Schema object')
        self._tools[name] = ({'name': name, 'description': description, 'parameters': deepcopy(parameters)}, handler)
        return self

    async def _start(self):
        async with self._start_lock:
            if self._closed:
                raise AgentPortError('client_closed')
            if self._process is None:
                try:
                    self._process = await asyncio.create_subprocess_exec(*self._command, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL, limit=_LIMIT + 1)
                    self._reader = asyncio.create_task(self._read())
                    result = await self._request('initialize', {'protocol': 1, 'agentEvents': True, 'appName': self._app_name, 'profile': self._profile}, start=False)
                    self._core_version = result.get('version')
                    self._capabilities = result.get('capabilities', {})
                    self._reasoning_effort_supported = result.get('capabilities', {}).get('reasoningEffort') is True
                    if result.get('protocol') != 1:
                        raise AgentPortError('protocol_error')
                except BaseException:
                    await self.close()
                    raise

    async def _send(self, frame, *, reply_to=None):
        if self._closed:
            raise AgentPortError('client_closed')
        data = (json.dumps(frame, separators=(',', ':'), ensure_ascii=False, allow_nan=False) + '\n').encode()
        if len(data) > _LIMIT:
            raise AgentPortError('message_too_large')
        async with self._write_lock:
            # Approval or tool replies can wait behind a different write. A
            # terminal response or local cancellation may retire them meanwhile.
            if reply_to is not None and not self._active(reply_to):
                return
            try:
                self._process.stdin.write(data)
                await self._process.stdin.drain()
            except (OSError, RuntimeError):
                raise AgentPortError('core_unavailable') from None

    async def _request(self, method, params=None, *, start=True, tools=None):
        approval = self._approval if method in ('run', 'resumeRun', 'sendAgentTurn', 'resumeAgentTurn', 'callTool') else None
        if start:
            await self._start()
        if method == 'getActivity' and self._capabilities.get('activity') is not True:
            raise AgentPortError('unsupported_activity')
        feature = 'vision' if method == 'inspectImage' else 'webSearch' if method == 'searchWeb' else 'agentSessions' if method.endswith(('AgentSession', 'AgentSessions', 'AgentTurn')) else None
        if feature and self._capabilities.get(feature) is not True:
            raise AgentPortError({'vision': 'unsupported_vision', 'webSearch': 'unsupported_web_search', 'agentSessions': 'unsupported_agent_sessions'}[feature])
        if method == 'createAgentSession' and params and 'reasoningEffort' in params:
            effort = params['reasoningEffort']
            if not isinstance(effort, str): raise AgentPortError('invalid_params')
            if not self._reasoning_effort_supported or effort == 'persistent' or effort == 'ultra' and self._capabilities.get('ultra') is not True:
                raise AgentPortError('unsupported_reasoning_effort')
        if params and params.get('webSearch', 'off') != 'off' and self._capabilities.get('webSearch') is not True:
            raise AgentPortError('unsupported_web_search')
        if method == 'run' and params and 'team' in params and self._capabilities.get('agentTeams') is not True:
            raise AgentPortError('unsupported_agent_teams')
        if method == 'run' and params and isinstance(params.get('team'), dict) and self._capabilities.get('agentTeamControls') is not True:
            team = params['team']
            members = (member for stage in team.get('stages', []) if isinstance(stage, list) for member in stage) if isinstance(team.get('stages', []), list) else ()
            if any(key in team for key in ('maxDepth', 'maxRepeatedCalls')) or any(isinstance(member, dict) and any(key in member for key in ('tools', 'budget')) for member in members):
                raise AgentPortError('unsupported_team_controls')
        if method in ('chat', 'run') and params and 'reasoningEffort' in params:
            if not isinstance(params['reasoningEffort'], str) or not isinstance(params.get('model'), str):
                raise AgentPortError('invalid_params')
            if not self._reasoning_effort_supported or params['reasoningEffort'] == 'persistent' or params['reasoningEffort'] == 'ultra' and self._capabilities.get('ultra') is not True:
                raise AgentPortError('unsupported_reasoning_effort')
        if method in ('chat', 'run', 'resumeRun', 'inspectImage', 'searchWeb', 'sendAgentTurn', 'resumeAgentTurn'):
            for key, low, high in [('maxTokens', 1, 1000000000), ('contextWindowTokens', 256, 100000000), ('timeoutMs', 1, 86400000), ('modelTimeoutMs', 1, 86400000), ('maxToolRounds', 1, 512), ('maxToolCalls', 1, 512), ('maxStagnantRounds', 0, 512)]:
                if key in params and (type(params[key]) is not int or not low <= params[key] <= high):
                    raise AgentPortError('invalid_params')
            if self._capabilities.get('longRuns') is not True and (any(k in params for k in ('modelTimeoutMs', 'maxStagnantRounds')) or params.get('timeoutMs', 0) > 600000 or params.get('maxToolRounds', 0) > 20 or params.get('maxToolCalls', 0) > 64):
                raise AgentPortError('unsupported')
        if method in ('chat', 'run', 'resumeRun', 'inspectImage', 'searchWeb', 'sendAgentTurn', 'resumeAgentTurn'):
            if 'autoCompact' in params and type(params['autoCompact']) is not bool: raise AgentPortError('invalid_params')
            if any(k in params for k in ('maxTokens', 'contextWindowTokens', 'autoCompact')) and self._capabilities.get('tokenUsage') is not True: raise AgentPortError('unsupported_token_usage')
        if method == 'getUsage' and self._capabilities.get('tokenUsage') is not True: raise AgentPortError('unsupported_token_usage')
        if method in ('saveChat', 'restoreChat', 'deleteChat', 'listChats'):
            if method != 'listChats' and (not isinstance(params.get('chatId'), str) or re.fullmatch(r'[A-Za-z0-9_-]{1,64}', params['chatId']) is None): raise AgentPortError('invalid_params')
            if self._capabilities.get('chatStorage') is not True: raise AgentPortError('unsupported_chat_storage')
        self._next_id += 1
        request_id = self._next_id
        future = asyncio.get_running_loop().create_future()
        state = {'cancelled': False}
        self._activity[request_id] = state
        self._pending[request_id] = future
        self._approvals[request_id] = approval
        if tools is not None:
            self._runs[request_id] = tools
        stream = None
        if method in ('chat', 'run', 'resumeRun', 'inspectImage', 'searchWeb', 'sendAgentTurn', 'resumeAgentTurn') and self._on_text:
            queue = asyncio.Queue()
            stream = self._spawn(self._text(queue, self._on_text, state))
            self._queues[request_id] = queue
        event_stream = None
        if method in ('run', 'resumeRun', 'inspectImage', 'searchWeb', 'sendAgentTurn', 'resumeAgentTurn') and self._on_event:
            event_queue = asyncio.Queue()
            event_stream = self._spawn(self._events(event_queue, self._on_event, state))
            self._event_queues[request_id] = event_queue
        try:
            await self._send({'jsonrpc': '2.0', 'id': request_id, 'method': method, 'params': params or {}})
            result = await future
            if stream:
                queue.put_nowait(None)
                await asyncio.shield(stream)
            return result
        except asyncio.CancelledError:
            state['cancelled'] = True
            try:
                await self._send({'jsonrpc': '2.0', 'method': 'cancel', 'params': {'id': request_id}})
            except Exception:
                pass
            raise
        finally:
            if self._closed: state['cancelled'] = True
            try:
                if stream and not stream.done() and not state['cancelled']:
                    queue.put_nowait(None)
                    await asyncio.shield(stream)
                if event_stream:
                    self._event_queues.pop(request_id, None)
                    event_queue.put_nowait(None)
                    if not state['cancelled']:
                        await asyncio.shield(event_stream)
            except asyncio.CancelledError:
                state['cancelled'] = True
                try: await self._send({'jsonrpc':'2.0','method':'cancel','params':{'id':request_id}})
                except Exception: pass
                raise
            finally:
                self._event_queues.pop(request_id, None)
                if event_stream and not event_stream.done(): event_stream.cancel()
                self._activity.pop(request_id, None)
                self._approvals.pop(request_id, None)
                self._pending.pop(request_id, None)
                self._runs.pop(request_id, None)
                if stream:
                    self._queues.pop(request_id, None)
                    if not stream.done(): stream.cancel()

    def _active(self, request_id):
        future = self._pending.get(request_id)
        return not self._closed and future is not None and not future.done() and not self._activity.get(request_id, {}).get('cancelled', True)

    def _spawn(self, coroutine):
        task = asyncio.create_task(coroutine)
        self._tasks.add(task)
        def completed(done):
            self._tasks.discard(done)
            if not done.cancelled(): done.exception()
        task.add_done_callback(completed)
        return task

    async def _read(self):
        try:
            while True:
                line = await self._process.stdout.readline()
                if not line:
                    break
                if len(line) > _LIMIT or not line.endswith(b'\n'):
                    raise ValueError()
                frame = json.loads(line.decode('utf-8'))
                if not isinstance(frame, dict) or frame.get('jsonrpc') != '2.0':
                    raise ValueError()
                if frame.get('method') in ('approve', 'tool', 'event', 'text') and not self._active(frame.get('params', {}).get('requestId')):
                    continue
                if frame.get('method') == 'approve' and isinstance(frame.get('id'), str):
                    self._spawn(self._approve(frame))
                elif frame.get('method') == 'tool' and isinstance(frame.get('id'), str):
                    self._spawn(self._tool(frame))
                elif frame.get('method') == 'event':
                    queue = self._event_queues.get(frame['params']['requestId'])
                    if queue is not None: queue.put_nowait(frame['params'])
                elif frame.get('method') == 'text':
                    queue = self._queues.get(frame['params']['requestId'])
                    if queue is not None:
                        queue.put_nowait(frame['params']['delta'])
                elif 'id' in frame:
                    future = self._pending.get(frame['id'])
                    if future and not future.done():
                        if 'error' in frame:
                            code = frame['error'].get('data', {}).get('code', 'core_error')
                            future.set_exception(AgentPortError(code, frame['error'].get('data')))
                        elif 'result' in frame:
                            future.set_result(frame['result'])
                        else:
                            raise ValueError()
                else:
                    raise ValueError()
        except asyncio.CancelledError:
            pass
        except Exception:
            pass
        finally:
            self._closed = True
            for future in list(self._pending.values()):
                if not future.done():
                    future.set_exception(AgentPortError('core_unavailable'))
            if self._process.returncode is None:
                self._process.kill()
            for queue in self._queues.values():
                queue.put_nowait(None)

    async def _events(self, queue, handler, state):
        while True:
            event = await queue.get()
            if event is None: return
            if state['cancelled'] or self._closed: continue
            try:
                if inspect.iscoroutinefunction(handler): await handler(event)
                else:
                    result = await asyncio.to_thread(lambda: handler(event) if not state['cancelled'] and not self._closed else None)
                    if inspect.isawaitable(result):
                        if state['cancelled'] or self._closed:
                            if inspect.iscoroutine(result): result.close()
                        else: await result
            except Exception: pass

    async def _text(self, queue, handler, state):
        while not self._closed:
            delta = await queue.get()
            if delta is None:
                return
            if state['cancelled']: continue
            try:
                result = handler(delta)
                if inspect.isawaitable(result):
                    await result
            except Exception:
                pass

    async def _tool(self, frame):
        response = {'jsonrpc': '2.0', 'id': frame['id']}
        try:
            params = frame['params']
            if not self._active(params['requestId']): return
            handler = self._runs[params['requestId']][params['name']][1]
            if not isinstance(params['arguments'], dict):
                raise ValueError()
            if inspect.iscoroutinefunction(handler):
                result = await handler(params['arguments'])
            else:
                result = await asyncio.to_thread(lambda: handler(params['arguments']) if self._active(params['requestId']) else None)
                if inspect.isawaitable(result):
                    if not self._active(params['requestId']):
                        if inspect.iscoroutine(result): result.close()
                        return
                    result = await result
            if not self._active(params['requestId']): return
            json.dumps(result, allow_nan=False)
            response['result'] = result
            if len((json.dumps(response, separators=(',', ':'), ensure_ascii=False) + '\n').encode()) > _LIMIT:
                del response['result']
                raise ValueError()
        except Exception:
            response.pop('result', None)
            response['error'] = {'code': -32000, 'message': 'tool_failed'}
        if not self._active(frame.get('params', {}).get('requestId')): return
        try:
            await self._send(response, reply_to=params['requestId'])
        except Exception:
            pass

    async def _approve(self, frame):
        allowed = False
        params = frame.get('params', {})
        request_id = params.get('requestId')
        future = self._pending.get(request_id)
        handler = self._approvals.get(request_id)
        try:
            if self._active(request_id) and handler and all(isinstance(params.get(k), str) for k in ('server', 'name', 'provider')) and isinstance(params.get('arguments'), dict):
                if inspect.iscoroutinefunction(handler): result = await handler(deepcopy(params))
                else:
                    result = await asyncio.to_thread(lambda: handler(deepcopy(params)) if self._active(request_id) else False)
                    if inspect.isawaitable(result):
                        if not self._active(request_id):
                            if inspect.iscoroutine(result): result.close()
                            return
                        result = await result
                allowed = result is True and not future.done() and self._pending.get(request_id) is future
        except Exception:
            pass
        if not self._active(request_id): return
        try: await self._send({'jsonrpc': '2.0', 'id': frame['id'], 'result': allowed}, reply_to=request_id)
        except Exception: pass

    async def configure(self, config):
        if not isinstance(config, dict): raise AgentPortError('invalid_params')
        return await self._request('configure', config)
    async def configure_file(self, path):
        with open(path, 'rb') as source: data = source.read(_LIMIT + 1)
        if len(data) > _LIMIT: raise AgentPortError('message_too_large')
        try:
            config = json.loads(data.decode('utf-8-sig'))
        except (ValueError, RecursionError):
            raise AgentPortError('invalid_params') from None
        if not isinstance(config, dict): raise AgentPortError('invalid_params')
        return await self.configure(config)
    async def get_activity(self):
        """Snapshot of this Core's activity, independent of host callback completion."""
        return await self._request('getActivity')
    async def list_tools(self): return await self._request('listTools')
    async def call_tool(self, name, arguments, *, timeout_ms=None):
        task = self._request('callTool', {'name': name, 'arguments': arguments})
        return await asyncio.wait_for(task, timeout_ms / 1000) if timeout_ms is not None else await task
    async def remember(self, key, value): return await self._request('remember', {'key': key, 'value': value})
    async def recall(self, key): return await self._request('recall', {'key': key})
    async def forget(self, key): return await self._request('forget', {'key': key})
    async def sign_in(self): return await self._request('signIn')
    async def get_session(self): return await self._request('getSession')
    async def sign_out(self): return await self._request('signOut')
    async def list_models(self): return await self._request('listModels')
    @staticmethod
    def _token_options(max_tokens, context_window_tokens, auto_compact):
        return {k: v for k, v in [('maxTokens', max_tokens), ('contextWindowTokens', context_window_tokens), ('autoCompact', auto_compact)] if v is not None}
    async def get_usage(self): return await self._request('getUsage')
    async def save_chat(self, chat_id): return await self._request('saveChat', {'chatId': chat_id})
    async def restore_chat(self, chat_id): return await self._request('restoreChat', {'chatId': chat_id})
    async def delete_chat(self, chat_id): return await self._request('deleteChat', {'chatId': chat_id})
    async def list_chats(self): return await self._request('listChats')
    async def inspect_image(self, image, text, *, detail=None, model=None, timeout_ms=None, max_tokens=None, context_window_tokens=None):
        if not isinstance(image, (bytes, bytearray, memoryview)): raise AgentPortError('invalid_params')
        with memoryview(image) as view:
            if not 0 < view.nbytes <= 2 * 1024 * 1024: raise AgentPortError('invalid_params')
            if type(image) is not bytes:
                image = view.tobytes()
        mime = 'image/png' if image.startswith(b'\x89PNG\r\n\x1a\n') else 'image/jpeg' if image.startswith(b'\xff\xd8\xff') else None
        if mime is None or detail not in (None, 'auto', 'low', 'high'): raise AgentPortError('invalid_params')
        params = {'text': text, 'image': base64.b64encode(image).decode('ascii'), 'mimeType': mime}
        params.update({k: v for k, v in [('detail', detail), ('model', model), ('timeoutMs', timeout_ms), ('maxTokens', max_tokens), ('contextWindowTokens', context_window_tokens)] if v is not None})
        return await self._request('inspectImage', params)
    async def search_web(self, text, *, web_search='required', model=None, timeout_ms=None, max_tokens=None, context_window_tokens=None):
        if web_search not in ('required', 'auto', 'off'): raise AgentPortError('invalid_params')
        params = {'text': text, 'webSearch': web_search}
        params.update({k: v for k, v in [('model', model), ('timeoutMs', timeout_ms), ('maxTokens', max_tokens), ('contextWindowTokens', context_window_tokens)] if v is not None})
        return await self._request('searchWeb', params)
    async def create_agent_session(self, name, *, model=None, instructions=None, reasoning_effort=None, persist=False, allowed_tools=None, summary=None):
        params = {'name': name, 'persist': persist, 'allowedTools': [] if allowed_tools is None else list(allowed_tools)}
        params.update({k: v for k, v in [('model', model), ('instructions', instructions), ('reasoningEffort', reasoning_effort), ('summary', summary)] if v is not None})
        return await self._request('createAgentSession', params)
    async def list_agent_sessions(self): return await self._request('listAgentSessions')
    async def get_agent_session(self, session_id): return await self._request('getAgentSession', {'sessionId': session_id})
    async def open_agent_session(self, session_id): return await self._request('openAgentSession', {'sessionId': session_id})
    async def close_agent_session(self, session_id): return await self._request('closeAgentSession', {'sessionId': session_id})
    async def delete_agent_session(self, session_id): return await self._request('deleteAgentSession', {'sessionId': session_id})
    async def update_agent_session(self, session_id, expected_revision, *, instructions=None, summary=None, allowed_tools=None, name=None):
        params = {'sessionId': session_id, 'expectedRevision': expected_revision}
        params.update({k: v for k, v in [('instructions', instructions), ('summary', summary), ('allowedTools', allowed_tools), ('name', name)] if v is not None})
        return await self._request('updateAgentSession', params)
    @staticmethod
    def _turn_options(options):
        names = {'timeout_ms': 'timeoutMs', 'model_timeout_ms': 'modelTimeoutMs', 'max_tokens': 'maxTokens', 'context_window_tokens': 'contextWindowTokens', 'auto_compact': 'autoCompact', 'max_tool_rounds': 'maxToolRounds', 'max_tool_calls': 'maxToolCalls', 'max_context_bytes': 'maxContextBytes', 'max_tool_result_bytes': 'maxToolResultBytes', 'max_stagnant_rounds': 'maxStagnantRounds', 'compact': 'compact', 'tool_identity': 'toolIdentity'}
        if options.keys() - names.keys(): raise AgentPortError('invalid_params')
        return {names[k]: v for k, v in options.items() if v is not None}
    async def send_agent_turn(self, session_id, turn_id, expected_revision, text, *, observations=None, web_search='off', **budgets):
        if web_search not in ('off', 'auto', 'required'): raise AgentPortError('invalid_params')
        params = self._turn_options(budgets)
        params.update({'sessionId': session_id, 'turnId': turn_id, 'expectedRevision': expected_revision, 'text': text, 'webSearch': web_search})
        if observations is not None: params['observations'] = list(observations)
        snapshot = dict(self._tools)
        params['tools'] = [deepcopy(tool[0]) for tool in snapshot.values()]
        return await self._request('sendAgentTurn', params, tools=snapshot)
    async def resume_agent_turn(self, session_id, turn_id, **budgets):
        params = self._turn_options(budgets)
        params.update({'sessionId': session_id, 'turnId': turn_id})
        snapshot = dict(self._tools)
        params['tools'] = [deepcopy(tool[0]) for tool in snapshot.values()]
        return await self._request('resumeAgentTurn', params, tools=snapshot)
    async def cancel_agent_turn(self, session_id, turn_id): return await self._request('cancelAgentTurn', {'sessionId': session_id, 'turnId': turn_id})
    async def pause_agent_turn(self, session_id, turn_id): return await self._request('pauseAgentTurn', {'sessionId': session_id, 'turnId': turn_id})
    async def get_agent_turn(self, session_id, turn_id): return await self._request('getAgentTurn', {'sessionId': session_id, 'turnId': turn_id})
    async def resolve_agent_turn(self, session_id, turn_id, call_id, result):
        return await self._request('resolveAgentTurn', {'sessionId': session_id, 'turnId': turn_id, 'callId': call_id, 'result': result})
    async def clear(self): return await self._request('clear')
    async def resume_after_limit(self): return await self._request('resumeAfterLimit')
    async def chat(self, text, *, reasoning_effort=None, model=None, instructions=None, timeout_ms=None, memory_keys=None, model_timeout_ms=None, max_tokens=None, context_window_tokens=None, auto_compact=None):
        return await self._conversation('chat', text, model, instructions, timeout_ms, memory_keys, self._token_options(max_tokens, context_window_tokens, auto_compact), reasoning_effort=reasoning_effort, model_timeout_ms=model_timeout_ms)
    async def run(self, text, *, reasoning_effort=None, model=None, instructions=None, timeout_ms=None, memory_keys=None,
                  max_tool_rounds=None, max_tool_calls=None, max_context_bytes=None,
                  max_tool_result_bytes=None, persist=False, compact=False, tool_identity=None, model_timeout_ms=None, max_stagnant_rounds=None, max_tokens=None, context_window_tokens=None, auto_compact=None, team=None):
        options = self._agent_options(max_tool_rounds, max_tool_calls, max_context_bytes, max_tool_result_bytes, None if compact is False else compact, tool_identity)
        options.update(self._token_options(max_tokens, context_window_tokens, auto_compact))
        if max_stagnant_rounds is not None: options['maxStagnantRounds'] = max_stagnant_rounds
        if persist is not False: options['persist'] = persist
        if team is not None: options['team'] = team
        return await self._conversation('run', text, model, instructions, timeout_ms, memory_keys, options, reasoning_effort, model_timeout_ms)
    @staticmethod
    def _agent_options(rounds, calls, context, results, compact, identity):
        return {k: v for k, v in [('maxToolRounds', rounds), ('maxToolCalls', calls),
                ('maxContextBytes', context), ('maxToolResultBytes', results),
                ('compact', compact), ('toolIdentity', identity)] if v is not None}
    async def pause(self, run_id): return await self._request('pauseRun', {'runId': run_id})
    async def cancel(self, run_id): return await self._request('cancelRun', {'runId': run_id})
    async def get_run(self, run_id): return await self._request('getRun', {'runId': run_id})
    async def list_runs(self): return await self._request('listRuns')
    async def delete_run(self, run_id): return await self._request('deleteRun', {'runId': run_id})
    async def resolve_run(self, run_id, call_id, result):
        return await self._request('resolveRun', {'runId': run_id, 'callId': call_id, 'result': result})
    async def resume(self, run_id, *, max_tool_rounds=None, max_tool_calls=None,
                     max_context_bytes=None, max_tool_result_bytes=None, timeout_ms=None,
                     compact=None, tool_identity=None, model_timeout_ms=None, max_stagnant_rounds=None, max_tokens=None, context_window_tokens=None, auto_compact=None):
        params = self._agent_options(max_tool_rounds, max_tool_calls, max_context_bytes, max_tool_result_bytes, compact, tool_identity)
        params.update(self._token_options(max_tokens, context_window_tokens, auto_compact))
        if model_timeout_ms is not None: params['modelTimeoutMs'] = model_timeout_ms
        if max_stagnant_rounds is not None: params['maxStagnantRounds'] = max_stagnant_rounds
        params['runId'] = run_id
        if timeout_ms is not None: params['timeoutMs'] = timeout_ms
        tools = dict(self._tools)
        params['tools'] = [entry[0] for entry in tools.values()]
        return await self._request('resumeRun', params, tools=tools)
    async def _conversation(self, method, text, model, instructions, timeout_ms, memory_keys, options=None, reasoning_effort=None, model_timeout_ms=None):
        params = {'text': text, **(options or {})}
        for key, value in [('reasoningEffort', reasoning_effort), ('model', model), ('instructions', instructions), ('timeoutMs', timeout_ms), ('modelTimeoutMs', model_timeout_ms)]:
            if value is not None: params[key] = value
        if memory_keys is not None: params['memoryKeys'] = list(memory_keys)
        tools = dict(self._tools) if method == 'run' else None
        if tools is not None:
            params['tools'] = [entry[0] for entry in tools.values()]
        return await self._request(method, params, tools=tools)
    async def close(self):
        self._closed = True
        if self._process:
            if self._process.returncode is None:
                self._process.stdin.close()
                try:
                    await asyncio.wait_for(self._process.wait(), timeout=2)
                except asyncio.TimeoutError:
                    if self._process.returncode is None:
                        self._process.kill()
            await self._process.wait()
        reader = getattr(self, '_reader', None)
        if reader and reader is not asyncio.current_task():
            reader.cancel()
            await asyncio.gather(reader, return_exceptions=True)
        tasks = list(self._tasks - {asyncio.current_task()})
        for task in tasks: task.cancel()
        # User callbacks may suppress cancellation indefinitely. They remain
        # tracked/observed until they finish, but closing never joins their work.
        await asyncio.sleep(0)
    async def __aenter__(self): return self
    async def __aexit__(self, *args): await self.close()
