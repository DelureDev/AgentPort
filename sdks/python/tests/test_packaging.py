import base64, csv, hashlib, io, pathlib, subprocess, sys, tempfile, unittest, zipfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2]))
from package_release import PY_VER

class WheelTests(unittest.TestCase):
    def test_platform_wheels(self):
        builder = pathlib.Path(__file__).resolve().parents[1] / 'build_wheel.py'
        temporary_root = builder.parent / '.validation'
        temporary_root.mkdir(exist_ok=True)
        for target in ['win_amd64', 'macosx_11_0_arm64', 'manylinux_2_35_x86_64', 'manylinux_2_35_aarch64']:
            with self.subTest(target=target), tempfile.TemporaryDirectory(dir=temporary_root) as temporary:
                root = pathlib.Path(temporary)
                core = root/'core'
                # Minimal machine headers exercise archive construction, never installed.
                header = bytearray(1024 * 1024 + 1)
                if target == 'win_amd64':
                    header[:2] = b'MZ'; header[60:64] = (64).to_bytes(4, 'little'); header[64:70] = b'PE\0\0\x64\x86'
                elif target == 'macosx_11_0_arm64': header[:8] = b'\xcf\xfa\xed\xfe\x0c\0\0\x01'
                else:
                    header[:6] = b'\x7fELF\x02\x01'; header[18:20] = (183 if target.endswith('aarch64') else 62).to_bytes(2, 'little')
                core.write_bytes(header)
                notices = root/'notices.md'
                notices.write_text('Third party fixture notice', encoding='utf8')
                subprocess.run([sys.executable, str(builder), '--binary', str(core), '--output', str(root), '--target', target, '--notices', str(notices)], check=True)
                with zipfile.ZipFile(next(root.glob('*.whl'))) as wheel:
                    self.assertEqual(pathlib.Path(wheel.filename).name, f"agentport-{PY_VER}-py3-none-{target}.whl")
                    self.assertIn(f"Version: {PY_VER}\n".encode(), wheel.read(f"agentport-{PY_VER}.dist-info/METADATA"))
                    binary = 'agentport/bin/agentport-core' + ('.exe' if target == 'win_amd64' else '')
                    self.assertEqual(wheel.read(binary), core.read_bytes())
                    self.assertEqual(wheel.read('agentport/__main__.py'), (builder.parent / 'agentport/__main__.py').read_bytes())
                    self.assertEqual(wheel.read('agentport/_doctor.py'), (builder.parent / 'agentport/_doctor.py').read_bytes())
                    self.assertEqual(wheel.read(f'agentport-{PY_VER}.dist-info/entry_points.txt'), b'[console_scripts]\nagentport = agentport._doctor:main\n')
                    self.assertIn(b'License-Expression: MIT', wheel.read(f'agentport-{PY_VER}.dist-info/METADATA'))
                    self.assertIn(b'Description-Content-Type: text/markdown', wheel.read(f'agentport-{PY_VER}.dist-info/METADATA'))
                    self.assertIn(b'# AgentPort Python SDK', wheel.read(f'agentport-{PY_VER}.dist-info/METADATA'))
                    self.assertIn(b'MIT License', wheel.read(f'agentport-{PY_VER}.dist-info/licenses/LICENSE'))
                    self.assertEqual(wheel.read(f'agentport-{PY_VER}.dist-info/licenses/THIRD_PARTY_NOTICES.md'), notices.read_bytes())
                    self.assertTrue((wheel.getinfo(binary).external_attr >> 16) & 0o100)
                    self.assertIn(f'Tag: py3-none-{target}', wheel.read(f'agentport-{PY_VER}.dist-info/WHEEL').decode())
                    for name, digest, length in csv.reader(io.StringIO(wheel.read(f'agentport-{PY_VER}.dist-info/RECORD').decode())):
                        if digest:
                            data = wheel.read(name)
                            self.assertEqual(int(length), len(data))
                            self.assertEqual(digest, 'sha256='+base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b'=').decode())

    def test_wrong_machine_rejected_before_archive_creation(self):
        builder = pathlib.Path(__file__).resolve().parents[1] / 'build_wheel.py'
        with tempfile.TemporaryDirectory() as temporary:
            root = pathlib.Path(temporary)
            binary = root / 'core'; binary.write_bytes(b'not an executable')
            result = subprocess.run([sys.executable, str(builder), '--binary', str(binary), '--output', str(root), '--target', 'win_amd64'], capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(list(root.glob('*.whl')), [])
