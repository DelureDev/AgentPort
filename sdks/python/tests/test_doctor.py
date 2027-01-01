import asyncio
import contextlib
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from agentport import AgentPort, AgentPortError
from agentport._doctor import diagnose, main, _cleanup


class DoctorTests(unittest.IsolatedAsyncioTestCase):
    async def test_real_transport_negotiation_is_fresh_and_safe(self):
        identities, methods = [], []
        def factory(app, profile):
            identities.append((app, profile))
            client = AgentPort(app, profile=profile, _command=[sys.executable, str(Path(__file__).with_name('fake_core.py'))])
            original = client._request
            async def request(method, *args, **kwargs):
                methods.append(method)
                return await original(method, *args, **kwargs)
            client._request = request
            return client
        first = await diagnose(_factory=factory)
        second = await diagnose(_factory=factory)
        self.assertEqual(first['status'], 'passed')
        self.assertEqual(first['session'], 'signed-out')
        self.assertEqual(first['protocol'], 1)
        self.assertIs(first['capabilities']['vision'], True)
        self.assertNotEqual(identities[0], identities[1])
        self.assertEqual(methods, ['initialize', 'getSession', 'initialize', 'getSession'])
        self.assertNotIn(identities[0][1], json.dumps(first))
        self.assertNotIn(str(Path.home()), json.dumps(second))

    async def test_untrusted_fields_errors_timeout_and_shutdown(self):
        class Fake:
            _core_version = 'private@example.test /secret/path'
            _capabilities = {'vision': 'true', 'webSearch': True, 'private': '/secret/path'}
            async def _start(self): pass
            async def get_session(self): return {'state': 'signed-out', 'email': 'private@example.test'}
            async def close(self): pass
        result = await diagnose(_factory=lambda *a, **k: Fake())
        self.assertEqual(result['coreVersion'], 'unknown')
        self.assertIs(result['capabilities']['vision'], False)
        self.assertIs(result['capabilities']['activity'], False)
        self.assertNotIn('private', json.dumps(result))
        class Failure(Fake):
            async def _start(self): raise AgentPortError('/secret/path private@example.test')
        result = await diagnose(_factory=lambda *a, **k: Failure())
        self.assertEqual(result['error'], 'diagnostic_failed')
        class Slow(Fake):
            async def _start(self): await asyncio.sleep(10)
        self.assertEqual((await diagnose(_factory=lambda *a, **k: Slow(), _timeout=.01))['error'], 'timeout')
        class Connected(Fake):
            async def get_session(self): return {'state':'connected', 'email':'private@example.test'}
        self.assertEqual((await diagnose(_factory=lambda *a, **k: Connected()))['status'], 'failed')


class DoctorCommandTests(unittest.TestCase):
    def test_command_exit_and_safe_json(self):
        async def passed(): return {'status': 'passed', 'sdkVersion': '0.8.1'}
        with patch('agentport._doctor.diagnose', passed), contextlib.redirect_stdout(io.StringIO()) as output:
            self.assertEqual(main(['doctor']), 0)
        self.assertEqual(json.loads(output.getvalue())['status'], 'passed')
        async def failed(): return {'status':'failed','error':'core_unavailable'}
        with patch('agentport._doctor.diagnose', failed), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(main(['doctor']), 1)

    def test_cleanup_only_empty_synthetic_profile(self):
        with tempfile.TemporaryDirectory() as root:
            profile = Path(root) / 'synthetic'; profile.mkdir()
            (profile / 'session.lock').touch()
            self.assertEqual(_cleanup(profile), 'removed')
            profile.mkdir(); (profile / 'session.enc').write_bytes(b'retain')
            self.assertEqual(_cleanup(profile), 'retained')
            self.assertEqual((profile / 'session.enc').read_bytes(), b'retain')
            (profile / 'session.enc').unlink(); (profile / 'session.lock').write_bytes(b'retain')
            self.assertEqual(_cleanup(profile), 'retained')
