"""Local-only wheel staging tests. Native smoke uses the explicit --smoke flag."""
import base64
import copy
import csv
from hashlib import sha256
import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
import warnings
import zipfile

sys.path.insert(0, str(Path(__file__).parents[1]))
import stage_python as stage


class StagePythonTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(); self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve(); self.packages = self.root/'packages'; self.packages.mkdir()
        self.output = self.root/'staged'
        self.fixture()

    def fixture(self):
        self.originals = {}
        for rid in stage.release.TARGETS:
            info = f'agentport-{stage.release.PY_VER}.dist-info/'
            values = {'agentport/__init__.py':b'package', 'agentport/__main__.py':b'main', 'agentport/_doctor.py':b'doctor',
                      'agentport/bin/'+stage.release.executable(rid): b'synthetic core',
                      info+'METADATA':f'Metadata-Version: 2.4\nName: agentport\nVersion: {stage.release.PY_VER}\nLicense-File: LICENSE\nLicense-File: THIRD_PARTY_NOTICES.md\n\nName: agentport\n'.encode(),
                      info+'WHEEL':f'Wheel-Version: 1.0\nRoot-Is-Purelib: false\nTag: py3-none-{stage.release.TARGETS[rid]}\n'.encode(),
                      info+'entry_points.txt':stage.ENTRYPOINT, info+'licenses/LICENSE':b'license',info+'licenses/THIRD_PARTY_NOTICES.md':b'notices',info+'RECORD':b''}
            entries = {}
            for name,data in values.items():
                entry = zipfile.ZipInfo(name); entry.create_system=3;entry.external_attr=(0o100755 if '/bin/' in name else 0o100644)<<16
                entries[name] = (entry,data)
            entries[info+'RECORD'] = (entries[info+'RECORD'][0],stage.record(entries,info+'RECORD'))
            self.write(rid,entries);self.originals[rid]=entries

    def write(self,rid,entries):
        with zipfile.ZipFile(self.packages/stage.release.wheel(rid),'w') as archive:
            for entry,data in entries.values():archive.writestr(entry,data)

    def test_identity_record_modes_and_inputs_preserved(self):
        before={p.name:p.read_bytes() for p in self.packages.iterdir()}
        with patch.object(stage.release,'verify') as verify:
            stage.stage(self.packages,self.output)
            verify.assert_called_once_with(self.packages)
        self.assertEqual(before,{p.name:p.read_bytes() for p in self.packages.iterdir()})
        for rid,original in self.originals.items():
            path=self.output/f'deluredev_agentport-{stage.release.PY_VER}-py3-none-{stage.release.TARGETS[rid]}.whl'
            with zipfile.ZipFile(path) as archive:
                info=f'deluredev_agentport-{stage.release.PY_VER}.dist-info/'
                self.assertIn(b'Name: deluredev-agentport\n',archive.read(info+'METADATA'))
                self.assertTrue(archive.read(info+'METADATA').endswith(b'\n\nName: agentport\n'))
                for name,(entry,data) in original.items():
                    if name.startswith('agentport/'):
                        self.assertEqual(archive.read(name),data)
                        self.assertEqual(archive.getinfo(name).external_attr,entry.external_attr)
                rows=list(csv.reader(io.StringIO(archive.read(info+'RECORD').decode())))
                self.assertEqual({row[0] for row in rows},set(archive.namelist()))
                for name,digest,size in rows:
                    if digest:
                        data=archive.read(name)
                        self.assertEqual(size,str(len(data)))
                        self.assertEqual(digest,'sha256='+base64.urlsafe_b64encode(sha256(data).digest()).rstrip(b'=').decode())
                self.assertEqual(archive.read(info+'entry_points.txt'),stage.ENTRYPOINT)
                self.assertEqual(archive.read(info+'licenses/LICENSE'),b'license')
                self.assertEqual(archive.read(info+'licenses/THIRD_PARTY_NOTICES.md'),b'notices')
        self.assertEqual((self.output/'SHA256SUMS').read_text(),stage.release.checksums(self.output))

    def test_rc_version_and_host_only_staging(self):
        with patch.object(stage.release,'PY_VER','1.0.0rc1'):
            self.fixture()
            with patch.object(stage.release,'verify_local') as verify, patch.object(stage,'host_rid',return_value='win-x64'):
                stage.stage(self.packages,self.output,local=True)
                verify.assert_called_once_with(self.packages,'win-x64')
            self.assertEqual(len(list(self.output.glob('*.whl'))),1)
            self.assertTrue((self.output/'deluredev_agentport-1.0.0rc1-py3-none-win_amd64.whl').exists())

    def test_verification_failure_and_existing_output_write_nothing(self):
        with patch.object(stage.release,'verify',side_effect=ValueError('bad input')):
            with self.assertRaisesRegex(ValueError,'bad input'):stage.stage(self.packages,self.output)
        self.assertFalse(self.output.exists())
        self.output.mkdir()
        marker=self.output/'keep'; marker.write_bytes(b'owner file')
        with self.assertRaisesRegex(ValueError,'new staging'):stage.stage(self.packages,self.output)
        self.assertEqual(marker.read_bytes(),b'owner file')
        with self.assertRaisesRegex(ValueError,'outside input'):
            stage.stage(self.packages,self.packages/'nested')

    def test_dotdot_aliases_cannot_stage_inside_verified_input(self):
        elsewhere=self.root/'elsewhere'; elsewhere.mkdir()
        before={p.name:p.read_bytes() for p in self.packages.iterdir()}
        aliases=[(self.packages,elsewhere/'..'/'packages'/'staged'),
                 (elsewhere/'..'/'packages',self.packages/'staged')]
        for packages,output in aliases:
            with self.subTest(packages=packages,output=output), patch.object(stage.release,'verify') as verify:
                with self.assertRaisesRegex(ValueError,'outside input'):
                    stage.stage(packages,output)
                verify.assert_not_called()
            self.assertEqual(before,{p.name:p.read_bytes() for p in self.packages.iterdir()})
            self.assertFalse((self.packages/'staged').exists())

    def test_original_link_ancestor_is_checked_before_normalization(self):
        target=self.root/'elsewhere'; target.mkdir()
        link=self.root/'alias'
        try: link.symlink_to(target,target_is_directory=True)
        except (OSError,NotImplementedError): self.skipTest('Host cannot create test symlinks')
        with self.assertRaisesRegex(ValueError,'Linked path'):
            stage.safe_path(link/'..'/'packages'/'staged')
        self.assertFalse((self.packages/'staged').exists())

    def test_tamper_and_unexpected_metadata_rejected_before_output(self):
        rid='win-x64';original=self.originals[rid]
        for field in ['agentport/__init__.py',f'agentport-{stage.release.PY_VER}.dist-info/METADATA']:
            entries=copy.deepcopy(original);entry,data=entries[field];entries[field]=(entry,b'tampered')
            self.write(rid,entries)
            with patch.object(stage.release,'verify'), self.assertRaises(ValueError):stage.stage(self.packages,self.output)
            self.assertFalse(self.output.exists())
        self.write(rid,original)

    def test_duplicate_traversal_and_link_rejected(self):
        rid='win-x64';path=self.packages/stage.release.wheel(rid)
        for bad in ['agentport/__init__.py','../escape.py']:
            self.write(rid,self.originals[rid])
            with warnings.catch_warnings():
                warnings.simplefilter('ignore',UserWarning)
                with zipfile.ZipFile(path,'a') as archive:archive.writestr(bad,b'bad')
            with patch.object(stage.release,'verify'), self.assertRaises(ValueError):stage.stage(self.packages,self.output)
            self.assertFalse(self.output.exists())
        entries=copy.deepcopy(self.originals[rid]);entries['agentport/__init__.py'][0].external_attr=0o120777<<16
        self.write(rid,entries)
        with self.assertRaisesRegex(ValueError,'Unsafe'):stage.read_wheel(path,rid)
