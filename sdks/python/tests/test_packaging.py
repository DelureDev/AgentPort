import base64, csv, hashlib, io, pathlib, subprocess, sys, tempfile, unittest, zipfile

class WheelTests(unittest.TestCase):
    def test_platform_wheels(self):
        builder = pathlib.Path(__file__).resolve().parents[1] / 'build_wheel.py'
        temporary_root = builder.parent / '.validation'
        temporary_root.mkdir(exist_ok=True)
        for target in ['win_amd64', 'macosx_11_0_arm64', 'manylinux_2_35_x86_64', 'manylinux_2_35_aarch64']:
            with self.subTest(target=target), tempfile.TemporaryDirectory(dir=temporary_root) as temporary:
                root = pathlib.Path(temporary)
                core = root/'core'
                core.write_bytes(b'package fixture, not executable')
                notices = root/'notices.md'
                notices.write_text('Third party fixture notice', encoding='utf8')
                subprocess.run([sys.executable, str(builder), '--binary', str(core), '--output', str(root), '--target', target, '--notices', str(notices)], check=True)
                with zipfile.ZipFile(next(root.glob('*.whl'))) as wheel:
                    binary = 'agentport/bin/agentport-core' + ('.exe' if target == 'win_amd64' else '')
                    self.assertEqual(wheel.read(binary), core.read_bytes())
                    self.assertIn(b'License-Expression: MIT', wheel.read('agentport-0.2.0.dist-info/METADATA'))
                    self.assertIn(b'MIT License', wheel.read('agentport-0.2.0.dist-info/licenses/LICENSE'))
                    self.assertEqual(wheel.read('agentport-0.2.0.dist-info/licenses/THIRD_PARTY_NOTICES.md'), notices.read_bytes())
                    self.assertTrue((wheel.getinfo(binary).external_attr >> 16) & 0o100)
                    self.assertIn(f'Tag: py3-none-{target}', wheel.read('agentport-0.2.0.dist-info/WHEEL').decode())
                    for name, digest, length in csv.reader(io.StringIO(wheel.read('agentport-0.2.0.dist-info/RECORD').decode())):
                        if digest:
                            data = wheel.read(name)
                            self.assertEqual(int(length), len(data))
                            self.assertEqual(digest, 'sha256='+base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b'=').decode())
