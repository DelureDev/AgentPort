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


class CliTests(unittest.TestCase):
    def test_default_and_aliases_select_offline_without_prompt(self):
        for flags in [[], ['--offline'], ['--simulate']]:
            with self.subTest(flags=flags), patch.object(sys, 'argv', ['check_live.py', '--installed', *flags]), patch.dict(sys.modules, {'agentport': types.SimpleNamespace(AgentPortError=type('Error', (Exception,), {}))}), patch.object(live, 'exercise', new_callable=AsyncMock) as exercise:
                self.assertEqual(live.main(), 0)
                exercise.assert_awaited_once_with(True, False, connect=False, inference=False, disconnect=False)

    def test_verified_install_forwards_all_opt_ins(self):
        flags = ['--account-check', '--connect', '--inference', '--ultra']
        with tempfile.TemporaryDirectory() as directory:
            wheel = Path(directory) / 'agentport-test-py3-none-test.whl'
            wheel.write_bytes(b'synthetic wheel; subprocess mocked')
            (wheel.parent / 'SHA256SUMS').write_text(hashlib.sha256(wheel.read_bytes()).hexdigest() + '  ' + wheel.name + '\n', encoding='ascii')
            modules = {'verify_install': types.SimpleNamespace(host_target=lambda: 'test'), 'package_release': types.SimpleNamespace(VER='test')}
            with patch.dict(sys.modules, modules), patch.object(sys, 'argv', ['check_live.py', '--packages', directory, *flags]), patch.object(live.subprocess, 'run') as install, patch.object(live.subprocess, 'call', return_value=0) as child:
                self.assertEqual(live.main(), 0)
            self.assertEqual(install.call_count, 2)
            self.assertEqual(child.call_args.args[0][-5:], ['--installed', *flags])

    def test_invalid_combinations_rejected_before_install(self):
        for flags in [['--ultra'], ['--offline', '--connect'], ['--disconnect', '--inference']]:
            with self.subTest(flags=flags), patch.object(sys, 'argv', ['check_live.py', *flags]), contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as error:
                live.main()
            self.assertEqual(error.exception.code, 2)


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
