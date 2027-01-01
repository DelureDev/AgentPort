"""Local builder and fresh-checkout CLI regression tests; never authorize accounts."""
import contextlib
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]

def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'scripts' / (name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module

builder = load('build_local')
live = load('check_live')


class LocalTests(unittest.TestCase):
    def setUp(self):
        rid = patch.object(builder, 'host_rid', return_value='win-x64')
        rid.start()
        self.addCleanup(rid.stop)


    def test_missing_packages_actionable_both_modes(self):
        with tempfile.TemporaryDirectory() as directory:
            for flags in [[], ['--offline']]:
                result = subprocess.run([sys.executable, ROOT / 'scripts/check_live.py', '--packages', directory, *flags], capture_output=True, text=True)
                self.assertEqual(result.returncode, 1)
                self.assertIn('build_local.py --sdk python', result.stdout)
                self.assertNotIn('Traceback', result.stderr)
                self.assertNotIn(directory, result.stdout + result.stderr)

    def test_selects_current_cargo_executable_with_explicit_target(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            stale = root / "release/agentport-core.exe"
            stale.parent.mkdir()
            stale.write_bytes(b"stale")
            native = root / "x86_64-pc-windows-msvc/release/agentport-core.exe"
            native.parent.mkdir(parents=True)
            native.write_bytes(b"fresh")
            artifact = json.dumps({"reason": "compiler-artifact", "executable": str(native),
                                   "target": {"name": "agentport-core", "kind": ["bin"]}})
            self.assertEqual(builder.built_binary(artifact, "win-x64").read_bytes(), b"fresh")
            for output in ["", artifact + "\n" + artifact, artifact.replace("agentport-core", "other")]:
                with self.assertRaises(ValueError):
                    builder.built_binary(output, "win-x64")

    def test_wheel_uses_the_same_frozen_native_bytes_as_other_sdks(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "agentport-core.exe"
            binary.write_bytes(b"fresh")
            (root / "LICENSE").write_text("fixture")

            def simulate(*args, **kwargs):
                if args[0] == "cargo":
                    return subprocess.CompletedProcess(args, 0, stdout=json.dumps({
                        "reason": "compiler-artifact", "executable": str(binary),
                        "target": {"name": "agentport-core", "kind": ["bin"]}}))
                if args[1] == "sdks/notices.py":
                    binary.write_bytes(b"concurrent build")
                    return
                self.assertEqual(args[1], "sdks/python/build_wheel.py")
                source = Path(args[args.index("--binary") + 1])
                self.assertEqual(source.read_bytes(), b"fresh")
                self.assertEqual(source.parent.name, "win-x64")
                raise RuntimeError("checked snapshot")

            with (patch.object(builder, "ROOT", root),
                  patch.object(builder.shutil, "which", return_value="tool"),
                  patch.object(builder.release, "check_machine"),
                  patch.object(builder, "run", side_effect=simulate)):
                with self.assertRaisesRegex(RuntimeError, "checked snapshot"):
                    builder.build("python")

    def test_dotnet_requires_stable_sdk_8_before_build(self):
        for versions in ["", "8.0.100-preview.1 [test]", "9.0.309 [test]\n10.0.100 [test]"]:
            with patch.object(builder.shutil, "which", return_value="tool"), \
                    patch.object(builder.subprocess, "check_output", return_value=versions), \
                    patch.object(builder, "run") as run:
                with self.assertRaisesRegex(ValueError, "SDK 8.0.x"):
                    builder.build("dotnet")
                run.assert_not_called()

    def test_missing_digest_and_mismatch_never_install(self):
        with tempfile.TemporaryDirectory() as directory:
            packages = Path(directory)
            wheel = packages / builder.release.wheel(builder.host_rid())
            wheel.write_bytes(b'not a real wheel')
            for manifest in [None, '0' * 64 + '  ' + wheel.name + '\n']:
                if manifest is not None:
                    (packages / 'SHA256SUMS').write_text(manifest)
                with patch('verify_install.host_target', return_value='win_amd64'), patch.object(sys, 'argv', ['check_live.py', '--packages', directory]), patch.object(live.subprocess, 'run') as install, contextlib.redirect_stdout(io.StringIO()) as output:
                    self.assertEqual(live.main(), 1)
                    install.assert_not_called()
                    self.assertIn('STOP', output.getvalue())

    def test_existing_output_preserved(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            output = root / 'out/local'
            output.mkdir(parents=True)
            marker = output / 'keep'
            marker.write_text('keep')
            with patch.object(builder, 'ROOT', root), patch.object(builder.shutil, 'which', return_value='tool'), patch.object(builder, 'run') as run:
                with self.assertRaisesRegex(ValueError, 'must be empty'):
                    builder.build('python')
                run.assert_not_called()
            self.assertEqual(marker.read_text(), 'keep')

    def test_external_target_respected_and_default_temporary(self):
        for external in [None, str(ROOT.parent / 'builder-test-target')]:
            with tempfile.TemporaryDirectory() as directory:
                captured = []
                def stop(*args, **kwargs):
                    captured.append(kwargs['env']['CARGO_TARGET_DIR'])
                    raise subprocess.CalledProcessError(1, 'cargo')
                env = {} if external is None else {'CARGO_TARGET_DIR': external}
                with patch.object(builder, 'ROOT', Path(directory)), patch.object(builder.shutil, 'which', return_value='tool'), patch.dict(builder.os.environ, env, clear=True), patch.object(builder, 'run', side_effect=stop):
                    with self.assertRaises(subprocess.CalledProcessError):
                        builder.build('python')
                if external:
                    self.assertEqual(captured, [external])
                else:
                    self.assertFalse(Path(captured[0]).exists())
                    self.assertNotIn(str(ROOT), captured[0])


if __name__ == '__main__':
    unittest.main()
