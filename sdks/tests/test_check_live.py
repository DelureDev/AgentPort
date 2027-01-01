"""Synthetic release-check consent and persistent-profile regressions; no account access."""
import asyncio
import contextlib
import hashlib
import tempfile
import importlib.util
import io
from pathlib import Path
import sys
import types
import unittest
from unittest.mock import AsyncMock, patch

spec = importlib.util.spec_from_file_location('release_live', Path(__file__).resolve().parents[2] / 'scripts/check_live.py')
live = importlib.util.module_from_spec(spec)
spec.loader.exec_module(live)


class ConsentTests(unittest.TestCase):
    def test_only_yes_on_terminal_grants_consent(self):
        for reply, expected in [('y', True), (' YES ', True), ('', False), ('CONNECT', False), ('TEST', False), ('no', False)]:
            with self.subTest(reply=reply), patch.object(live.sys, 'stdin') as stdin, patch('builtins.input', return_value=reply), contextlib.redirect_stdout(io.StringIO()):
                stdin.isatty.return_value = True
                self.assertEqual(live.consent('Synthetic'), expected)

    def test_redirected_stdin_never_reads_or_grants(self):
        with patch.object(live.sys, 'stdin') as stdin, patch('builtins.input') as read, contextlib.redirect_stdout(io.StringIO()):
            stdin.isatty.return_value = False
            self.assertFalse(live.consent('Synthetic'))
            read.assert_not_called()


class ProfileTests(unittest.IsolatedAsyncioTestCase):
    async def run_check(self, state='connected', warning=False, **options):
        calls = []
        class Client:
            text_callback = None
            event_callbacks = []
            tool = None
            chats = 0
            def __init__(self, app, *, profile):
                calls.append(('open', app, profile))
            async def get_session(self):
                return {'state': state, **({'warning': 'synthetic'} if warning else {})}
            async def list_models(self):
                calls.append(('models',))
                return [{'slug': 'synthetic', 'reasoningEfforts': ['low', 'high']}]
            async def sign_in(self):
                nonlocal state
                state = 'connected'
                calls.append(('sign_in',))
                return {'state': 'connected'}
            async def sign_out(self):
                calls.append(('sign_out',))
                return {'state': 'signed-out'}
            async def close(self):
                calls.append(('close',))
            def on_text(self, callback):
                self.text_callback = callback
            def on_event(self, callback):
                self.event_callbacks = [*self.event_callbacks, callback]
            def register_tool(self, name, description, schema, callback):
                self.tool = callback
            async def clear(self):
                pass
            async def chat(self, *args, **kwargs):
                calls.append(('chat',))
                self.chats += 1
                self.text_callback('synthetic')
                return '42' if self.chats == 3 else '37'
            async def run(self, *args, **kwargs):
                calls.append(('run',))
                self.tool({})
                for _ in range(2):
                    for callback in self.event_callbacks:
                        callback({'type': 'model.started', 'model': 'synthetic', 'reasoningEffort': 'low'})
                return '173'
        module = types.SimpleNamespace(AgentPort=Client, AgentPortError=RuntimeError)
        with patch.dict(sys.modules, {'agentport': module}), contextlib.redirect_stdout(io.StringIO()):
            await live.exercise(False, **options)
        return calls

    async def test_account_check_reuses_profile_without_login_generation_or_logout(self):
        calls = await self.run_check()
        self.assertEqual([c for c in calls if c[0] == 'open'], [('open', live.APP, live.PROFILE)] * 2)
        self.assertEqual([c[0] for c in calls], ['open', 'close', 'open', 'models', 'close'])

    async def test_missing_session_never_auto_connects(self):
        with patch.object(live, 'consent', side_effect=AssertionError('Unexpected prompt')):
            calls = await self.run_check('signed-out')
        self.assertEqual([c[0] for c in calls], ['open', 'close'])

    async def test_redirected_connect_and_inference_fail_closed(self):
        with patch.object(live.sys, 'stdin') as stdin, patch('builtins.input') as read:
            stdin.isatty.return_value = False
            self.assertNotIn(('sign_in',), await self.run_check('signed-out', connect=True))
            await self.run_check(inference=True)
            await self.run_check(inference=True, vision=True, web_search=True,
                                 agent_session=True, multimodal_session=True)
            read.assert_not_called()

    async def test_generation_requires_flag_and_consent_and_preserves_session(self):
        with patch.object(live, 'consent', return_value=True) as consent:
            calls = await self.run_check(inference=True)
        consent.assert_called_once()
        self.assertEqual(len([c for c in calls if c[0] == 'chat']), 3)
        self.assertIn(('run',), calls)
        self.assertNotIn(('sign_out',), calls)

    async def test_disconnect_is_explicit(self):
        calls = await self.run_check(disconnect=True)
        self.assertEqual([c[0] for c in calls], ['open', 'sign_out', 'close'])

    async def test_connect_requires_explicit_flag_and_consent(self):
        with patch.object(live, 'consent', return_value=True) as consent:
            calls = await self.run_check('signed-out', connect=True)
        consent.assert_called_once()
        self.assertIn(('sign_in',), calls)
        self.assertNotIn(('sign_out',), calls)

    async def test_memory_only_session_is_rejected(self):
        with self.assertRaisesRegex(RuntimeError, 'protected_session_required'):
            await self.run_check(warning=True)

    async def test_new_checks_require_inference_and_explicit_consent(self):
        for feature in ('vision', 'web_search', 'agent_session', 'multimodal_session'):
            for inference in (False, True):
                with self.subTest(feature=feature, inference=inference), patch.object(live, 'consent', return_value=False), patch.object(live, 'check_vision', new_callable=AsyncMock) as vision, patch.object(live, 'check_web_search', new_callable=AsyncMock) as search, patch.object(live, 'check_agent_session', new_callable=AsyncMock) as session:
                    calls = await self.run_check(inference=inference, **{feature: True})
                    vision.assert_not_awaited()
                    search.assert_not_awaited()
                    session.assert_not_awaited()
                    self.assertNotIn(('chat',), calls)

    async def test_selected_checks_replace_basic_inference_and_report_request_bound(self):
        with patch.object(live, 'consent', return_value=True) as consent, patch.object(live, 'check_vision', new_callable=AsyncMock) as vision, patch.object(live, 'check_web_search', new_callable=AsyncMock) as search, patch.object(live, 'check_agent_session', new_callable=AsyncMock) as session:
            calls = await self.run_check(inference=True, vision=True, web_search=True, agent_session=True, multimodal_session=True)
            self.assertIn('up to 11 model requests', consent.call_args.args[0])
            vision.assert_awaited_once()
            search.assert_awaited_once()
            self.assertEqual(session.await_count, 2)
            self.assertNotIn(('chat',), calls)
            self.assertNotIn(('run',), calls)


class CliTests(unittest.TestCase):
    def test_default_and_aliases_select_offline_without_prompt(self):
        for flags in [[], ['--offline'], ['--simulate']]:
            with self.subTest(flags=flags), patch.object(sys, 'argv', ['check_live.py', '--installed', *flags]), patch.dict(sys.modules, {'agentport': types.SimpleNamespace(AgentPortError=type('Error', (Exception,), {}))}), patch.object(live, 'exercise', new_callable=AsyncMock) as exercise:
                self.assertEqual(live.main(), 0)
                exercise.assert_awaited_once_with(True, False, connect=False, inference=False, disconnect=False)

    def test_verified_install_forwards_all_opt_ins(self):
        flags = ['--account-check', '--connect', '--inference', '--vision', '--web-search', '--agent-session', '--multimodal-session']
        self.check_forwarded_flags(flags)

    def test_verified_install_preserves_legacy_ultra_opt_ins(self):
        self.check_forwarded_flags(['--account-check', '--connect', '--inference', '--ultra'])

    def check_forwarded_flags(self, flags):
        with tempfile.TemporaryDirectory() as directory:
            wheel = Path(directory) / 'agentport-test-py3-none-test.whl'
            wheel.write_bytes(b'synthetic wheel; subprocess mocked')
            (wheel.parent / 'SHA256SUMS').write_text(hashlib.sha256(wheel.read_bytes()).hexdigest() + '  ' + wheel.name + '\n', encoding='ascii')
            modules = {'verify_install': types.SimpleNamespace(host_target=lambda: 'test'), 'package_release': types.SimpleNamespace(PY_VER='test')}
            with patch.dict(sys.modules, modules), patch.object(sys, 'argv', ['check_live.py', '--packages', directory, *flags]), patch.object(live.subprocess, 'run') as install, patch.object(live.subprocess, 'call', return_value=0) as child:
                self.assertEqual(live.main(), 0)
            self.assertEqual(install.call_count, 2)
            self.assertEqual(child.call_args.args[0][-(len(flags) + 1):], ['--installed', *flags])

    def test_invalid_combinations_rejected_before_install(self):
        for flags in [['--ultra'], ['--offline', '--connect'], ['--disconnect', '--inference'],
                      ['--vision'], ['--web-search'], ['--agent-session'], ['--multimodal-session'],
                      ['--offline', '--vision', '--inference'], ['--ultra', '--vision', '--inference']]:
            with self.subTest(flags=flags), patch.object(sys, 'argv', ['check_live.py', *flags]), contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as error:
                live.main()
            self.assertEqual(error.exception.code, 2)


class FeatureTests(unittest.IsolatedAsyncioTestCase):
    class Client:
        def __init__(self):
            self.calls = []
            self.turns = 0
            self.fail = False
        def register_tool(self, name, description, schema, callback):
            self.tool = callback
        async def inspect_image(self, image, prompt, **options):
            self.image = image
            return {'text': 'red SENSITIVE_RESPONSE'}
        async def search_web(self, prompt, **options):
            self.search_options = options
            return {'text': 'SENSITIVE_RESPONSE', 'searchPerformed': True,
                    'searchCalls': [{'status': 'completed', 'action': 'search'}],
                    'citations': [{'url': 'https://www.python.org/'}]}
        async def create_agent_session(self, name, **options):
            self.create_options = options
            return {'sessionId': 'synthetic', 'revision': 0}
        async def send_agent_turn(self, session_id, turn_id, revision, text, **options):
            self.calls.append(('turn', session_id, turn_id, revision, options))
            self.turns += 1
            if self.fail:
                raise RuntimeError('synthetic_failure')
            if self.turns == 1:
                self.tool({})
            result = await self.search_web('', **{})
            result.update(status='completed', revision=self.turns,
                          text='173 red SENSITIVE_RESPONSE' if self.turns == 1 else '42 SENSITIVE_RESPONSE')
            return result
        async def close_agent_session(self, session_id):
            self.calls.append(('close', session_id))
        async def open_agent_session(self, session_id):
            return {'sessionId': session_id, 'revision': self.turns}
        async def delete_agent_session(self, session_id):
            self.calls.append(('delete', session_id))

    async def test_generated_image_has_valid_pixels_and_crc(self):
        import struct
        import zlib
        image = live.synthetic_image()
        self.assertEqual(image[:8], b'\x89PNG\r\n\x1a\n')
        offset, kinds = 8, []
        while offset < len(image):
            size = struct.unpack('!I', image[offset:offset+4])[0]
            kind = image[offset+4:offset+8]
            data = image[offset+8:offset+8+size]
            self.assertEqual(struct.unpack('!I', image[offset+8+size:offset+12+size])[0], zlib.crc32(kind + data))
            kinds.append(kind)
            if kind == b'IDAT':
                self.assertEqual(zlib.decompress(data), (b'\0' + b'\xff\0\0' * 32) * 32)
            offset += size + 12
        self.assertEqual(kinds, [b'IHDR', b'IDAT', b'IEND'])

    async def test_feature_contracts_and_no_response_disclosure(self):
        client = self.Client()
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            await live.check_vision(client, 'synthetic')
            await live.check_web_search(client, 'synthetic')
            await live.check_agent_session(client, 'synthetic', multimodal=True)
        self.assertNotIn('SENSITIVE_RESPONSE', output.getvalue())
        self.assertEqual(client.image, live.synthetic_image())
        self.assertTrue(client.create_options['persist'])
        self.assertEqual(client.create_options['allowed_tools'], ['local.lookup_sample'])
        turns = [c for c in client.calls if c[0] == 'turn']
        self.assertEqual([c[3] for c in turns], [0, 1])
        self.assertEqual([c[4]['web_search'] for c in turns], ['required', 'off'])
        self.assertEqual(turns[0][4]['observations'], ['red SENSITIVE_RESPONSE'])
        self.assertTrue(all(c[4]['tool_identity'] == 'agentport-owner-check-v1' for c in turns))
        self.assertEqual(client.calls[-1], ('delete', 'synthetic'))

    async def test_failed_session_still_cleans_its_own_state(self):
        client = self.Client()
        client.fail = True
        with self.assertRaisesRegex(RuntimeError, 'synthetic_failure'):
            await live.check_agent_session(client, 'synthetic')
        self.assertEqual(client.calls[-2:], [('close', 'synthetic'), ('delete', 'synthetic')])

    async def test_knowledge_or_unrelated_citations_never_pass_search(self):
        for result in [{}, {'searchPerformed': False},
                       {'searchPerformed': True, 'searchCalls': [], 'citations': [{'url':'https://www.python.org/'}]},
                       {'searchPerformed': True, 'searchCalls':[{'status':'completed','action':'search'}],
                        'citations':[{'url':'https://unrelated.example/'}]}]:
            with self.subTest(result=result), self.assertRaisesRegex(RuntimeError, 'web_search_behavior'):
                live.verify_search(result)


class UltraTests(unittest.IsolatedAsyncioTestCase):
    async def test_ultra_synthetic_contract(self):
        calls = []
        class Client:
            def on_event(self, callback):
                self.callback = callback
            async def run(self, prompt, **kwargs):
                self.options = kwargs
                for kind in ['agent.started', 'agent.started', 'agent.completed', 'agent.completed']:
                    self.callback({'type': kind, 'runId': 'synthetic'})
                return '29 41'
            async def get_run(self, run_id):
                return {'reasoningEffort': 'ultra'}
        client = Client()
        with contextlib.redirect_stdout(io.StringIO()):
            await live.check_ultra(client, [{'slug': 'synthetic', 'reasoningEfforts': ['ultra']}], calls)
        self.assertEqual(client.options['reasoning_effort'], 'ultra')
        self.assertEqual(client.options['max_tool_calls'], 2)
        self.assertEqual(client.options['max_tool_rounds'], 1)


if __name__ == '__main__':
    unittest.main()
