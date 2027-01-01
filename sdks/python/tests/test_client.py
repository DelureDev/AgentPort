import asyncio, pathlib, sys, unittest
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
from agentport import AgentPort, AgentPortError

class ClientTests(unittest.IsolatedAsyncioTestCase):
    async def test_handler_cannot_swallow_public_cancellation_or_block_close(self):
        for kind in ('event', 'text'):
            for hold_cleanup in (False, True):
                entered, caught, release = asyncio.Event(), asyncio.Event(), asyncio.Event()
                seen = []
                async def handler(value):
                    seen.append(value['seq'] if kind == 'event' else value)
                    if len(seen) == 1:
                        entered.set()
                        try: await asyncio.Event().wait()
                        except asyncio.CancelledError:
                            caught.set()
                            if hold_cleanup: await release.wait()
                self.client.on_event(handler if kind == 'event' else None)
                self.client.on_text(handler if kind == 'text' else None)
                task = asyncio.create_task(self.client.run('callback-terminal') if kind == 'event' else self.client.chat('callback-text'))
                try:
                    await asyncio.wait_for(entered.wait(), 2)
                    await self.client.get_session() # Terminal response parsed while #1 is held.
                    task.cancel()
                    done, _ = await asyncio.wait([task], timeout=.5)
                    self.assertIn(task, done, 'Public cancellation waited on application cleanup')
                    with self.assertRaises(asyncio.CancelledError): await task
                    await asyncio.wait_for(caught.wait(), 2)
                    self.assertEqual(seen, [1] if kind == 'event' else ['a'])
                    self.assertFalse(self.client._event_queues or self.client._queues or self.client._activity)
                finally:
                    release.set()
                    if not task.done(): task.cancel()
                    await asyncio.gather(task, return_exceptions=True)
                    await asyncio.sleep(0)

    async def test_close_does_not_join_cancellation_resistant_application_callback(self):
        entered, caught, release = asyncio.Event(), asyncio.Event(), asyncio.Event()
        async def handler(value):
            entered.set()
            try: await asyncio.Event().wait()
            except asyncio.CancelledError:
                caught.set()
                await release.wait()
        self.client.on_event(handler)
        task = asyncio.create_task(self.client.run('callback-cancel'))
        try:
            await asyncio.wait_for(entered.wait(), 2)
            closing = asyncio.create_task(self.client.close())
            await asyncio.wait_for(caught.wait(), 2)
            done, _ = await asyncio.wait([closing], timeout=.5)
            self.assertIn(closing, done, 'Close joined application callback cleanup')
            await closing
        finally:
            release.set()
            task.cancel()
            await asyncio.gather(task, return_exceptions=True)
            if 'closing' in locals(): await asyncio.gather(closing, return_exceptions=True)

    async def test_queued_text_cancelled_during_terminal_drain(self):
        entered, release = asyncio.Event(), asyncio.Event()
        seen = []
        async def handler(delta):
            seen.append(delta)
            if delta == 'a':
                entered.set()
                await release.wait()
        self.client.on_text(handler)
        task = asyncio.create_task(self.client.chat('callback-text'))
        await asyncio.wait_for(entered.wait(), 2)
        await self.client.get_session()
        task.cancel()
        release.set()
        with self.assertRaises(asyncio.CancelledError): await task
        self.assertEqual(seen, ['a'])
        self.assertFalse(self.client._event_queues or self.client._queues or self.client._activity)

    async def test_terminal_and_cancelled_callback_lifetime(self):
        for mode in ('terminal','cancel','drain-cancel'):
            entered, release = asyncio.Event(), asyncio.Event()
            events, texts, tools, approvals = [], [], [], []
            async def event(value):
                events.append(value['seq'])
                if value['seq'] == 1:
                    entered.set()
                    await release.wait()
            self.client.on_event(event).on_text(texts.append).on_approval(lambda p: approvals.append(p) or True)
            self.client.register_tool('echo','Echo',{},lambda p: tools.append(p))
            task = asyncio.create_task(self.client.run('callback-'+('terminal' if mode == 'drain-cancel' else mode)))
            await asyncio.wait_for(entered.wait(), 2)
            await self.client.get_session() # Reader has parsed all preceding frames.
            if mode != 'terminal':
                task.cancel()
                with self.assertRaises(asyncio.CancelledError): await asyncio.wait_for(task, 2)
                release.set()
            else:
                release.set()
                self.assertEqual(await task, 'done')
            await self.client.get_session()
            self.assertEqual(events, [1,2] if mode == 'terminal' else [1])
            self.assertEqual((texts,tools,approvals), ([],[],[]))

    async def test_oversized_buffer_is_rejected_before_copy_or_startup(self):
        class NoCopy(bytearray):
            def __bytes__(self):
                raise AssertionError("copied oversized image")
        import tracemalloc
        source = NoCopy(3 * 1024 * 1024)
        for image in (source, memoryview(source).cast('I')):
            tracing = tracemalloc.is_tracing()
            if not tracing:
                tracemalloc.start()
            try:
                with self.assertRaisesRegex(AgentPortError, 'invalid_params'):
                    await self.client.inspect_image(image, 'test')
                if not tracing:
                    self.assertLess(tracemalloc.get_traced_memory()[1], 1024 * 1024)
            finally:
                if not tracing:
                    tracemalloc.stop()
        self.assertIsNone(self.client._process)

    async def test_standalone_search_events_are_drained_on_success_and_failure(self):
        events = []
        self.client.on_event(lambda e: events.append(e["type"]))
        await self.client.search_web("test")
        with self.assertRaisesRegex(AgentPortError, "search_unconfirmed"):
            await self.client.search_web("error")
        self.assertEqual(events, ["web_search.started", "web_search.completed",
                                  "web_search.started", "web_search.failed"])

    async def test_new_capabilities_and_structured_requests(self):
        import base64
        image = b'\x89PNG\r\n\x1a\nsynthetic'
        seen, events = [], []
        self.client.on_text(seen.append).on_event(events.append)
        result = await self.client.inspect_image(image, 'describe', detail='high', max_tokens=50)
        self.assertEqual(base64.b64decode(result['image']), image)
        self.assertEqual(result['mimeType'], 'image/png')
        self.assertEqual(result['detail'], 'high')
        self.assertTrue((await self.client.search_web('research'))['searchPerformed'])
        self.assertEqual((await self.client.search_web('research'))['webSearch'], 'required')
        session = await self.client.create_agent_session('test')
        self.assertEqual(session['allowedTools'], [])
        self.assertFalse(session['persist'])
        self.assertEqual(await self.client.list_agent_sessions(), [])
        for method in (self.client.get_agent_session, self.client.open_agent_session, self.client.close_agent_session, self.client.delete_agent_session):
            self.assertEqual((await method('s1'))['sessionId'], 's1')
        self.assertEqual((await self.client.update_agent_session('s1', 4, summary='safe'))['expectedRevision'], 4)
        self.client.register_tool('echo', 'Echo', {'type':'object'}, lambda args: args['value'])
        turn = await self.client.send_agent_turn('s1', 't1', 4, 'tool-test', observations=['note'])
        self.assertEqual(turn['toolResult'], 'ok')
        self.assertEqual(turn['webSearch'], 'off')
        self.assertEqual(turn['tools'][0]['name'], 'echo')
        self.assertEqual((await self.client.resume_agent_turn('s1', 't1', max_tokens=50))['maxTokens'], 50)
        for method in (self.client.cancel_agent_turn, self.client.pause_agent_turn, self.client.get_agent_turn):
            self.assertEqual((await method('s1', 't1'))['turnId'], 't1')
        self.assertEqual((await self.client.resolve_agent_turn('s1', 't1', 'c1', {'ok':True}))['result'], {'ok':True})
        self.assertIn('new-text', seen)
        self.assertTrue(events)
        with self.assertRaisesRegex(AgentPortError, 'invalid_params'): await self.client.resume_agent_turn('s1', 't1', model='changed')
        with self.assertRaisesRegex(AgentPortError, 'invalid_params'): await self.client.inspect_image(b'GIF89a', 'describe')
        with self.assertRaisesRegex(AgentPortError, 'invalid_params'): await self.client.inspect_image(b'x' * (2 * 1024 * 1024 + 1), 'describe')
        with self.assertRaisesRegex(AgentPortError, 'message_too_large'): await self.client.inspect_image(image, 'x' * (8 * 1024 * 1024))
        with self.assertRaisesRegex(AgentPortError, 'invalid_params'): await self.client.search_web('x', web_search='yes')
        legacy = AgentPort('Test', profile='legacy', _command=self.client._command)
        try:
            for call, code in [(legacy.inspect_image(image, 'x'), 'unsupported_vision'), (legacy.search_web('x'), 'unsupported_web_search'), (legacy.create_agent_session('x'), 'unsupported_agent_sessions')]:
                with self.assertRaisesRegex(AgentPortError, code): await call
        finally: await legacy.close()

    async def test_session_search_and_strict_capability_guards(self):
        no_search = AgentPort('Test', profile='no-search', _command=self.client._command)
        truthy = AgentPort('Test', profile='truthy', _command=self.client._command)
        try:
            self.assertEqual((await no_search.send_agent_turn('s1', 't1', 0, 'safe'))['webSearch'], 'off')
            with self.assertRaisesRegex(AgentPortError, 'unsupported_web_search'):
                await no_search.send_agent_turn('s1', 't1', 0, 'safe', web_search='auto')
            with self.assertRaisesRegex(AgentPortError, 'unsupported_vision'):
                await truthy.inspect_image(b'\xff\xd8\xff', 'safe')
            created = await self.client.create_agent_session('persist', persist=True, allowed_tools=['local.read_status'])
            self.assertTrue(created['persist'])
            self.assertEqual(created['allowedTools'], ['local.read_status'])
        finally:
            await no_search.close()
            await truthy.close()

    async def test_new_request_cancellation(self):
        task = asyncio.create_task(self.client.search_web('wait'))
        await asyncio.sleep(.1)
        task.cancel()
        with self.assertRaises(asyncio.CancelledError): await task
        self.assertEqual((await self.client.search_web('next'))['text'], 'next')

    async def test_team_controls_and_080_guard(self):
        import json
        basic = {'stages': [[{'name': 'analyst', 'instructions': 'Analyze'}]]}
        controls = [dict(basic, maxDepth=1), dict(basic, maxRepeatedCalls=0)]
        for field, value in [('tools', []), ('tools', ['local.double', 'catalog.search']), ('budget', {}), ('budget', {'maxModelCalls': 2, 'maxToolCalls': 3, 'maxToolRounds': 1, 'maxTokens': 100, 'maxContextBytes': 4096, 'maxToolResultBytes': 1024})]:
            controls.append({'stages': [[dict(basic['stages'][0][0], **{field: value})]]})
        for team in controls:
            self.assertEqual(json.loads(await self.client.run('effort-echo', team=team))['team'], team)
        older = AgentPort('Test', profile='v080', _command=self.client._command)
        try:
            self.assertEqual(json.loads(await older.run('effort-echo', team=basic))['team'], basic)
            for team in controls:
                with self.assertRaisesRegex(AgentPortError, '^unsupported_team_controls$'):
                    await older.run('effort-echo', team=team)
        finally: await older.close()

    async def test_reverse_replies_recheck_request_after_writer_contention(self):
        from types import SimpleNamespace
        for finish in ('cancel', 'terminal'):
            client = AgentPort('Test')
            sent, reached = [], asyncio.Event()
            async def drain(): pass
            client._process = SimpleNamespace(stdin=SimpleNamespace(write=sent.append, drain=drain))
            pending = client._pending[42] = asyncio.get_running_loop().create_future()
            client._activity[42] = {'cancelled': False}
            async def allow(_):
                reached.set()
                return True
            client._approvals[42] = allow
            client._runs[42] = {'echo': ({}, allow)}
            params = {'name':'echo', 'server':'fixture', 'arguments':{}, 'provider':'chatgpt', 'requestId':42}
            tasks = []
            async with client._write_lock:
                for method, handler in [('approve',client._approve), ('tool',client._tool)]:
                    reached.clear()
                    tasks.append(asyncio.create_task(handler({'id':method+'-held', 'params':params})))
                    await asyncio.wait_for(reached.wait(), 2)
                    self.assertFalse(tasks[-1].done())
                if finish == 'cancel': pending.cancel()
                else: pending.set_result(None)
            await asyncio.wait_for(asyncio.gather(*tasks), 2)
            self.assertEqual(sent, [], finish)

    async def test_approval_preserves_member_identity_and_denies(self):
        seen = []
        self.client.on_approval(lambda p: seen.append(p) or False)
        self.assertFalse(await self.client.call_tool('sample.echo', {'value': 2}))
        self.assertEqual(seen[0]['callId'], 'member-call-1')
        self.assertEqual(seen[0]['agent'], 'analyst')
        self.assertEqual(seen[0]['arguments'], {'value': 2})

    async def asyncSetUp(self):
        self.client = AgentPort('Test', _command=[sys.executable, str(pathlib.Path(__file__).with_name('fake_core.py'))])
    async def asyncTearDown(self): await self.client.close()
    async def test_team_forwarding_and_legacy_guard(self):
        import json
        team = {'stages': [[{'name': 'analyst', 'instructions': 'Analyze', 'model': 'child-model', 'reasoningEffort': 'high'}, {'name': 'critic', 'instructions': 'Find risks'}], [{'name': 'reviewer', 'instructions': 'Review earlier outputs'}]]}
        p = json.loads(await self.client.run('effort-echo', model='fake', team=team, persist=True))
        self.assertEqual(p['team'], team)
        self.assertTrue(p['persist'])
        self.assertNotIn('team', json.loads(await self.client.run('effort-echo')))
        for method in (self.client.chat, self.client.resume):
            with self.assertRaises(TypeError): await method('effort-echo', team=team)
        legacy = AgentPort('Test', profile='legacy', _command=self.client._command)
        try:
            with self.assertRaisesRegex(AgentPortError, '^unsupported_agent_teams$'):
                await legacy.run('effort-echo', team=team)
            self.assertNotIn('team', json.loads(await legacy.run('effort-echo')))
        finally:
            await legacy.close()

    async def test_usage_options(self):
        self.assertIsNone(await self.client.get_usage())
        for method in (self.client.save_chat, self.client.restore_chat, self.client.delete_chat): self.assertIsNone(await method('saved'))
        self.assertEqual(await self.client.list_chats(), [{'chatId': 'saved', 'updatedAtMs': 123, 'turns': 2}])
        import json
        for method in (self.client.chat, self.client.run):
            value = json.loads(await method('effort-echo', max_tokens=1000000000, context_window_tokens=256, auto_compact=False))
            self.assertEqual(value['maxTokens'], 1000000000)
            self.assertIs(value['autoCompact'], False)
            for opts in ({'max_tokens': True}, {'max_tokens': 0}, {'max_tokens': 1000000001}, {'context_window_tokens': 255}, {'context_window_tokens': 100000001}, {'auto_compact': 1}):
                with self.assertRaisesRegex(AgentPortError, '^invalid_params$'): await method('effort-echo', **opts)
        with self.assertRaisesRegex(AgentPortError, '^invalid_params$'): await self.client.save_chat('bad/id')
        legacy = AgentPort('Test', profile='legacy', _command=self.client._command)
        try:
            for method in (legacy.chat, legacy.run):
                with self.assertRaisesRegex(AgentPortError, '^unsupported_token_usage$'): await method('effort-echo', auto_compact=False)
            with self.assertRaisesRegex(AgentPortError, '^unsupported_token_usage$'): await legacy.resume('r1', max_tokens=1)
            with self.assertRaisesRegex(AgentPortError, '^unsupported_token_usage$'): await legacy.get_usage()
            for method in (legacy.save_chat, legacy.restore_chat, legacy.delete_chat):
                with self.assertRaisesRegex(AgentPortError, '^unsupported_chat_storage$'): await method('valid-id')
            with self.assertRaisesRegex(AgentPortError, '^unsupported_chat_storage$'): await legacy.list_chats()
        finally: await legacy.close()

    async def test_long_runs(self):
        import json
        for effort in ('ultra',):
            value = json.loads(await self.client.run('effort-echo', model='fake', reasoning_effort=effort, timeout_ms=86400000, model_timeout_ms=86400000, max_tool_rounds=512, max_tool_calls=512, max_stagnant_rounds=0))
            self.assertEqual(value['reasoningEffort'], effort)
            self.assertEqual(value['maxStagnantRounds'], 0)
        for options in ({'timeout_ms': 86400001}, {'model_timeout_ms': 0}, {'max_tool_calls': 513}, {'max_stagnant_rounds': -1}, {'timeout_ms': True}):
            with self.assertRaisesRegex(AgentPortError, '^invalid_params$'): await self.client.run('effort-echo', **options)
        older = AgentPort('Test', profile='effort-only', _command=self.client._command)
        try:
            for effort in ('ultra', 'persistent'):
                with self.assertRaisesRegex(AgentPortError, '^unsupported_reasoning_effort$'): await older.chat('effort-echo', model='fake', reasoning_effort=effort)
        finally: await older.close()
        legacy = AgentPort('Test', profile='legacy', _command=self.client._command)
        try:
            for options in ({'model_timeout_ms': 1}, {'max_stagnant_rounds': 3}, {'timeout_ms': 86400000}, {'max_tool_rounds': 512}):
                with self.assertRaisesRegex(AgentPortError, '^unsupported$'): await legacy.run('effort-echo', **options)
        finally: await legacy.close()

    async def test_persistent_deferred(self):
        for profile in ('default', 'legacy'):
            client = AgentPort('Test', profile=profile, _command=self.client._command)
            try:
                for method in (client.chat, client.run):
                    with self.assertRaisesRegex(AgentPortError, '^unsupported_reasoning_effort$'):
                        await method('effort-echo', model='fake', reasoning_effort='persistent')
            finally: await client.close()

    async def test_reasoning_effort(self):
        import json
        models = await self.client.list_models()
        self.assertEqual(models[0]['reasoningEfforts'], ['low', 'high'])
        self.assertEqual(models[0]['defaultReasoningEffort'], 'low')
        self.assertNotIn('reasoningEfforts', models[1])
        for method in (self.client.chat, self.client.run):
            self.assertEqual(json.loads(await method('effort-echo', model='fake', reasoning_effort='high'))['reasoningEffort'], 'high')
            self.assertNotIn('reasoningEffort', json.loads(await method('effort-echo')))
            with self.assertRaisesRegex(AgentPortError, '^invalid_params$'):
                await method('effort-echo', reasoning_effort='high')
        legacy = AgentPort('Test', profile='legacy', _command=self.client._command)
        try:
            for method in (legacy.chat, legacy.run):
                with self.assertRaisesRegex(AgentPortError, '^unsupported_reasoning_effort$'):
                    await method('effort-echo', model='fake', reasoning_effort='high')
                self.assertNotIn('reasoningEffort', json.loads(await method('effort-echo')))
        finally: await legacy.close()
        for options in ({'model': 'fake'}, {'reasoning_effort': 'high'}):
            with self.assertRaises(TypeError): await self.client.resume('r1', **options)

    async def test_agent_terminal_events_and_lifecycle(self):
        events = []
        async def event(e):
            await asyncio.sleep(.001)
            events.append(e['seq'])
        self.client.on_event(event)
        with self.assertRaises(AgentPortError) as error:
            await self.client.run('agent-test', max_tool_rounds=20, max_tool_calls=64, persist=True)
        self.assertEqual(error.exception.data['runId'], 'r1')
        self.assertTrue(error.exception.data['resumable'])
        self.assertEqual(events, [1, 2, 3])
        with self.assertRaises(AgentPortError): await self.client.resume('r1')
        self.assertEqual(events, [1, 2, 3, 1, 2, 3])
        for method in (self.client.pause, self.client.cancel, self.client.get_run, self.client.delete_run):
            self.assertEqual(await method('r1'), {'runId': 'r1'})
        self.assertEqual(await self.client.list_runs(), [])
        self.assertEqual((await self.client.resolve_run('r1', 'c1', {'receipt': 1}))['result'], {'receipt': 1})

    async def test_invalid_config(self):
        import tempfile
        with tempfile.TemporaryDirectory() as root:
            config = pathlib.Path(root) / 'bad.json'
            config.write_text('{"private-marker": }', encoding='utf-8')
            with self.assertRaisesRegex(AgentPortError, '^invalid_params$'):
                await self.client.configure_file(config)
        with self.assertRaisesRegex(AgentPortError, '^invalid_params$'):
            await self.client.configure(None)

    async def test_v03(self):
        self.assertEqual(await self.client.configure({'provider': 'chatgpt'}), {'provider':'chatgpt','tools':[]})
        self.assertEqual(await self.client.list_tools(), [])
        self.assertIsNone(await self.client.remember('sample', 'stored'))
        self.assertEqual(await self.client.recall('sample'), 'stored')
        self.assertIsNone(await self.client.forget('sample'))
        self.assertFalse(await self.client.call_tool('sample.echo', {}))
        self.client.on_approval(lambda p: p['server'] == 'sample')
        self.assertTrue(await self.client.call_tool('sample.echo', {}))
        self.client.on_approval(lambda p: 1)
        self.assertFalse(await self.client.call_tool('sample.echo', {}))
        async def fail(p): raise ValueError('secret')
        self.client.on_approval(fail)
        self.assertFalse(await self.client.call_tool('sample.echo', {}))
        self.assertEqual(await self.client.chat('memory', memory_keys=['sample']), 'memory')

    async def test_surface_and_concurrency(self):
        self.assertEqual((await self.client.get_session())['state'], 'signed-out')
        self.assertEqual(await asyncio.gather(self.client.chat('one'), self.client.chat('two')), ['one', 'two'])
        self.assertEqual((await self.client.list_models())[0]['slug'], 'fake')
        await self.client.clear()
        await self.client.resume_after_limit()
        await self.client.sign_out()
    async def test_inline_and_async_tools(self):
        self.client.register_tool('echo', 'Echo', {'type':'object'}, lambda args: args)
        self.assertIn('ok', await self.client.run('go'))
        async def handler(args): return args
        self.client.register_tool('echo', 'Echo', {}, handler)
        self.assertIn('ok', await self.client.run('go'))
    async def test_tool_error_is_safe(self):
        def fail(args): raise ValueError('secret')
        self.client.register_tool('echo', 'Echo', {}, fail)
        result = await self.client.run('go')
        self.assertIn('tool_failed', result)
        self.assertNotIn('secret', result)
    async def test_events(self):
        event = asyncio.Event()
        self.client.on_text(lambda delta: event.set())
        await self.client.chat('hello')
        await asyncio.wait_for(event.wait(), 2)
    async def test_ordered_deltas_finish_before_chat(self):
        received = []
        async def handler(delta):
            if delta == "a": await asyncio.sleep(.05)
            received.append(delta)
        self.client.on_text(handler)
        await self.client.chat('ordered')
        self.assertEqual(received, list('abc'))

    async def test_tool_snapshot(self):
        self.client.register_tool('echo', 'original', {}, lambda args: 'original')
        running = asyncio.create_task(self.client.run('go'))
        await asyncio.sleep(0)
        self.client.register_tool('echo', 'replacement', {}, lambda args: 'replacement')
        self.assertIn('original', await running)
        self.assertIn('replacement', await self.client.run('go'))

    async def test_bad_process(self):
        with self.assertRaises(AgentPortError): await self.client.chat('malformed')
    async def test_exit(self):
        with self.assertRaises(AgentPortError): await self.client.chat('exit')
    async def test_close_in_callback(self):
        closed = asyncio.Event()
        async def handler(delta):
            await asyncio.sleep(.05)
            await self.client.close()
            closed.set()
        self.client.on_text(handler)
        await asyncio.wait_for(self.client.chat('ordered'), 4)
        self.assertTrue(closed.is_set())

    async def test_close(self):
        await self.client.close()
        with self.assertRaises(AgentPortError): await self.client.get_session()
    async def test_cancellation(self):
        task = asyncio.create_task(self.client.chat('wait'))
        await asyncio.sleep(.1)
        task.cancel()
        with self.assertRaises(asyncio.CancelledError): await task
        self.assertEqual(await self.client.chat('after'), 'after')
    async def test_oversized_request(self):
        with self.assertRaises(AgentPortError): await self.client.chat('x' * (8 * 1024 * 1024))
        self.assertEqual(await self.client.chat('after'), 'after')
    async def test_close_pending(self):
        task = asyncio.create_task(self.client.chat('wait'))
        await asyncio.sleep(.1)
        await self.client.close()
        with self.assertRaises(AgentPortError): await task
    async def test_oversized_tool_result(self):
        self.client.register_tool('echo', 'Echo', {}, lambda args: 'x' * (8 * 1024 * 1024))
        self.assertIn('tool_failed', await self.client.run('go'))
