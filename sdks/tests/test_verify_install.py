"""Read-only verifier selection tests; no core launch or real profile access."""
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import Mock, patch
import sys
import types

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import package_release as release

spec = importlib.util.spec_from_file_location('verify_install', Path(__file__).parents[1] / 'verify_install.py')
verify = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verify)


class SelectionTests(unittest.TestCase):
    def test_interop_requires_node_24_before_installing_servers(self):
        for major, interop, allowed in ((21, False, False), (22, False, True),
                                        (22, True, False), (23, True, False), (24, True, True)):
            parser = Mock()
            with self.subTest(major=major, interop=interop), patch.object(
                    verify.subprocess, "check_output", return_value=f"v{major}.0.0"):
                verify.check_node(parser, "node", interop)
                if allowed:
                    parser.error.assert_not_called()
                else:
                    parser.error.assert_called_once()
                    self.assertIn("24+" if interop else "22+", parser.error.call_args.args[0])

    def test_supported_hosts(self):
        for system, arch, expected in [
            ('Windows', 'AMD64', 'win_amd64'),
            ('Darwin', 'arm64', 'macosx_11_0_arm64'),
            ('Linux', 'x86_64', 'manylinux_2_35_x86_64'),
            ('Linux', 'aarch64', 'manylinux_2_35_aarch64'),
        ]:
            with self.subTest(system=system, arch=arch):
                self.assertEqual(verify.host_target(system, arch), expected)
        with self.assertRaises(ValueError):
            verify.host_target('Darwin', 'x86_64')
        with self.assertRaises(ValueError):
            verify.host_target('Windows', 'ARM64')

    def test_missing_and_ambiguous_artifacts_fail(self):
        for entries in [[], [Path('one.tgz'), Path('two.tgz')]]:
            directory = Mock()
            directory.glob.return_value = entries
            with self.assertRaises(ValueError):
                verify.single(directory, '*.tgz')

    def test_profile_names_unique_and_safe(self):
        names = {verify.profile() for _ in range(100)}
        self.assertEqual(len(names), 100)
        for name in names:
            self.assertRegex(name, r'^sdk-verify-[0-9a-f]{32}$')

    def test_matching_archive_selection_with_all_platforms_present(self):
        import tempfile
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            for system, arch, rid in [('Windows','AMD64','win-x64'), ('Darwin','arm64','osx-arm64'), ('Linux','x86_64','linux-x64'), ('Linux','aarch64','linux-arm64')]:
                target = verify.host_target(system, arch)
                for name in [f'agentport-{release.PY_VER}-py3-none-{target}.whl', f'agentport-connector-{release.VER}-{rid}.tgz', f'AgentPort.{rid}.{release.VER}.nupkg']:
                    (root / name).touch()
            for system, arch, rid in [('Windows','AMD64','win-x64'), ('Darwin','arm64','osx-arm64'), ('Linux','x86_64','linux-x64'), ('Linux','aarch64','linux-arm64')]:
                wheel, npm, nuget = verify.select_artifacts(root, system, arch)
                self.assertEqual(npm.name, f'agentport-connector-{release.VER}-{rid}.tgz')
                self.assertEqual(nuget.name, f'AgentPort.{rid}.{release.VER}.nupkg')
                self.assertIn(verify.host_target(system, arch), wheel.name)


class LocalOptionTests(unittest.TestCase):
    def test_dotnet_discovery_and_consumers_disable_first_use_writes(self):
        import tempfile
        inherited = {'USESHAREDCOMPILATION': 'true',
                     'DOTNET_ADD_GLOBAL_TOOLS_TO_PATH': '1',
                     'DOTNET_GENERATE_ASPNET_CERTIFICATE': 'true'}
        with tempfile.TemporaryDirectory() as directory, patch.dict(verify.os.environ, inherited):
            root = Path(directory)
            with (patch.object(sys, 'argv', ['verify_install.py', directory]),
                  patch.object(release, 'verify'),
                  patch.object(verify, 'select_artifacts', return_value=(root,) * 3),
                  patch.object(verify, 'host_rid', return_value='win-x64'),
                  patch.object(verify.shutil, 'which', side_effect=lambda name: name),
                  patch.object(verify, 'check_node'),
                  patch.object(Path, 'is_file', return_value=True),
                  patch.object(verify.subprocess, 'check_output', return_value='8.0.428 [sdk]') as discovery,
                  patch.object(verify, 'run', side_effect=RuntimeError('before install')) as consumer):
                with self.assertRaisesRegex(RuntimeError, 'before install'):
                    verify.main()
            self.assertEqual(discovery.call_args.args[0], ['dotnet', '--list-sdks'])
            env = consumer.call_args.args[2]
            self.assertEqual(env.get('DOTNET_ADD_GLOBAL_TOOLS_TO_PATH'), '0')
            self.assertEqual(env.get('DOTNET_GENERATE_ASPNET_CERTIFICATE'), '0')
            self.assertEqual([v for k, v in env.items() if k.upper() == 'USESHAREDCOMPILATION'], ['false'])
            self.assertEqual(Path(env['DOTNET_CLI_HOME']), consumer.call_args.args[1] / 'dotnet-home')
            self.assertEqual(discovery.call_args.kwargs['env'], env)
            self.assertFalse(Path(env['DOTNET_CLI_HOME']).exists())
            for name, value in inherited.items():
                self.assertEqual(verify.os.environ[name], value)

    def test_explicit_local_option_dispatch(self):
        import tempfile
        for local in [False, True]:
            with self.subTest(local=local), tempfile.TemporaryDirectory() as directory:
                release = types.ModuleType('package_release')
                release.verify = Mock()
                release.verify_local = Mock()
                smoke = types.ModuleType('mcp_smoke')
                smoke.run_smoke = Mock()
                smoke.run_reconnect = Mock()
                examples = types.ModuleType('example_smoke')
                examples.run_examples = Mock()
                examples.run_catalog = Mock()
                args = ['verify_install.py', directory] + (['--local'] if local else [])
                with patch.dict(sys.modules, {'package_release': release, 'mcp_smoke': smoke, 'example_smoke': examples}), patch.object(sys, 'argv', args), patch.object(verify, 'host_rid', return_value='win-x64'), patch.object(verify, 'select_artifacts', side_effect=RuntimeError('verified')):
                    with self.assertRaisesRegex(RuntimeError, 'verified'):
                        verify.main()
                if local:
                    release.verify_local.assert_called_once_with(Path(directory).resolve(), 'win-x64')
                    release.verify.assert_not_called()
                else:
                    release.verify.assert_called_once_with(Path(directory).resolve())
                    release.verify_local.assert_not_called()

    def test_native_windows_uses_interpreter_platform(self):
        with patch.object(verify.os, 'name', 'nt'), patch.object(verify.sysconfig, 'get_platform', return_value='win-amd64'), patch.object(verify.platform, 'machine', side_effect=AssertionError('WMI unavailable')):
            self.assertEqual(verify.host_target(), 'win_amd64')
            # Explicit machine inputs still validate synthetic hosts strictly.
            with self.assertRaises(ValueError):
                verify.host_target('Windows', 'ARM64')
        for target in ['win32', 'win-arm64']:
            with patch.object(verify.os, 'name', 'nt'), patch.object(verify.sysconfig, 'get_platform', return_value=target):
                with self.assertRaises(ValueError):
                    verify.host_target()
