"""Offline compatibility runner validation; never executes a native fixture."""
import importlib.util
import io
from pathlib import Path
import shutil
import stat
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import warnings
import zipfile

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('check_compat', ROOT / 'scripts/check_compat.py')
compat = importlib.util.module_from_spec(spec)
spec.loader.exec_module(compat)


class CompatibilityTests(unittest.TestCase):
    def test_dotnet_first_use_cannot_register_temporary_tools_or_certificates(self):
        inherited = {'DOTNET_ADD_GLOBAL_TOOLS_TO_PATH': '1',
                     'DOTNET_GENERATE_ASPNET_CERTIFICATE': 'true'}
        with tempfile.TemporaryDirectory() as temporary, patch.dict('os.environ', inherited):
            env = compat.isolated_env(Path(temporary))
            self.assertEqual(env.get('DOTNET_ADD_GLOBAL_TOOLS_TO_PATH'), '0')
            self.assertEqual(env.get('DOTNET_GENERATE_ASPNET_CERTIFICATE'), '0')
            self.assertEqual(Path(env['DOTNET_CLI_HOME']), Path(temporary) / 'dotnet-home')
            self.assertTrue(Path(env['DOTNET_CLI_HOME']).is_dir())
            for name, value in inherited.items():
                self.assertEqual(compat.os.environ[name], value)

    def test_dotnet_build_does_not_share_a_compiler_that_can_lock_temp_files(self):
        with tempfile.TemporaryDirectory() as temporary, patch.dict('os.environ', {'UseSharedCompilation': 'true'}):
            root = Path(temporary)
            env = compat.isolated_env(root)
            self.assertTrue(Path(env['TEMP']).is_relative_to(root))
            self.assertEqual(env.get('UseSharedCompilation'), 'false')
            self.assertEqual(compat.os.environ['UseSharedCompilation'], 'true')

    def test_selected_archive_members_only_and_duplicate_rejection(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            archive = root / 'fixture.zip'
            with zipfile.ZipFile(archive, 'w') as stream:
                stream.writestr('../outside', b'never extracted')
                stream.writestr('fixed/member', b'expected')
            self.assertEqual(compat.zip_member(archive, 'fixed/member'), b'expected')
            self.assertFalse((root.parent / 'outside').exists())
            with warnings.catch_warnings():
                warnings.simplefilter('ignore', UserWarning)
                with zipfile.ZipFile(archive, 'a') as stream:
                    stream.writestr('fixed/member', b'changed')
            with self.assertRaisesRegex(ValueError, 'duplicate'):
                compat.zip_member(archive, 'fixed/member')
            link = zipfile.ZipInfo('link')
            link.external_attr = (stat.S_IFLNK | 0o777) << 16
            with zipfile.ZipFile(archive, 'w') as stream:
                stream.writestr(link, b'/never-follow')
            with self.assertRaisesRegex(ValueError, 'Unsafe'):
                compat.zip_member(archive, 'link')

    def test_tar_links_and_traversal_are_not_extracted(self):
        with tempfile.TemporaryDirectory() as temporary:
            archive = Path(temporary) / 'fixture.tgz'
            with tarfile.open(archive, 'w:gz') as stream:
                entry = tarfile.TarInfo('package/dist/index.js')
                entry.type = tarfile.SYMTYPE
                entry.linkname = '../../outside'
                stream.addfile(entry)
            with self.assertRaisesRegex(ValueError, 'Unsafe'):
                compat.tar_member(archive, 'package/dist/index.js')

    def test_profile_environment_is_isolated_and_injection_removed(self):
        with tempfile.TemporaryDirectory() as temporary, patch.dict('os.environ', {'NODE_OPTIONS':'--require=private', 'PYTHONPATH':'private', 'DOTNET_STARTUP_HOOKS':'private'}):
            root = Path(temporary)
            env = compat.isolated_env(root)
            self.assertNotIn('NODE_OPTIONS', env)
            self.assertNotIn('PYTHONPATH', env)
            self.assertNotIn('DOTNET_STARTUP_HOOKS', env)
            for key in ['HOME','USERPROFILE','APPDATA','LOCALAPPDATA','XDG_DATA_HOME','NUGET_PACKAGES']:
                self.assertTrue(Path(env[key]).is_relative_to(root))
                self.assertTrue(Path(env[key]).is_dir())

    @unittest.skipUnless(shutil.which('node'), 'Node is required for signature rejection')
    def test_unapproved_legacy_manifest_stops_before_candidate_or_native_execution(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root/'proofs').mkdir()
            (root/'proofs/agentport-release.json').write_bytes(b'{}')
            (root/'proofs/agentport-release.sig').write_bytes(b'not a signature')
            (root/'packages').mkdir()
            rid = compat.host_rid()
            names = [f'agentport-0.8.1-py3-none-{compat.packages.TARGETS[rid]}.whl', f'agentport-connector-0.8.1-{rid}.tgz', f'AgentPort.{rid}.0.8.1.nupkg','SHA256SUMS']
            for name in names:
                (root/'packages'/name).write_bytes(b'untrusted, must never execute')
            real_which = shutil.which
            with patch.object(compat.shutil, 'which', side_effect=lambda name: real_which(name) if name=='node' else 'unused-dotnet'), patch.object(compat.packages, 'verify_local') as candidate:
                with self.assertRaises(RuntimeError):
                    compat.check(root, root/'unused')
                candidate.assert_not_called()

    def test_authentication_subprocess_uses_scrubbed_environment_from_the_start(self):
        captured = {}
        inherited = {'NODE_OPTIONS':'--require=private', 'NODE_PATH':'private',
                     'LD_PRELOAD':'private', 'DYLD_INSERT_LIBRARIES':'private',
                     'HOME':'private-home', 'OPENAI_API_KEY':'private',
                     'AWS_SESSION_TOKEN':'private', 'GH_TOKEN':'private',
                     'UNRECOGNIZED_CREDENTIAL':'private'}
        def authenticate(command, cwd, env):
            captured.update(command=command, env=env)
            self.assertEqual(Path(command[1]).name, 'authenticate.mjs')
            for key in inherited:
                if key != 'HOME':
                    self.assertNotIn(key, env)
            self.assertNotEqual(env['HOME'], inherited['HOME'])
            for key in ['HOME','USERPROFILE','APPDATA','LOCALAPPDATA','TEMP','NUGET_PACKAGES']:
                self.assertTrue(Path(env[key]).is_dir())
                self.assertIn('agentport-compat-', str(Path(env[key]).parent))
            raise RuntimeError('Stop after inspecting authentication environment')
        with patch.dict('os.environ', inherited), patch.object(compat.shutil, 'which', side_effect=lambda name: 'trusted-'+name), patch.object(compat, 'ordinary', return_value=b'fixture'), patch.object(compat, 'run', side_effect=authenticate), patch.object(compat.packages, 'verify_local') as candidate:
            with self.assertRaisesRegex(RuntimeError, 'Stop after inspecting'):
                compat.check(Path('unused-fixture'), Path('unused-candidates'))
            candidate.assert_not_called()
        self.assertIn('env', captured)
        self.assertFalse(Path(captured['env']['HOME']).exists())

    def test_failed_consumer_output_is_not_exposed(self):
        result = subprocess.CompletedProcess(['fixture'], 1, b'private path', b'private account')
        with patch.object(compat.subprocess, 'run', return_value=result):
            with self.assertRaisesRegex(RuntimeError, r'Compatibility subprocess failed \(exit 1\)') as error:
                compat.run(['fixture'], ROOT, {})
            self.assertNotIn('private', str(error.exception))
