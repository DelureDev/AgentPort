"""Archive verification tests use padded machine headers, never installed or shipped."""
import importlib.util
import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location('package_release', Path(__file__).parents[1] / 'package_release.py')
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)


def machine(rid):
    data = bytearray(1024 * 1024 + 1)
    if rid == 'win-x64':
        data[:2] = b'MZ'; data[60:64] = (64).to_bytes(4, 'little'); data[64:70] = b'PE\0\0\x64\x86'
    elif rid == 'osx-arm64': data[:8] = b'\xcf\xfa\xed\xfe\x0c\0\0\x01'
    else:
        data[:6] = b'\x7fELF\x02\x01'; data[18:20] = (183 if rid == 'linux-arm64' else 62).to_bytes(2, 'little')
    return bytes(data)


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.output = self.root / 'packages'; self.output.mkdir()
        self.cores = self.root / 'cores'; self.cores.mkdir()
        self.notices = b'No uncovered license/notice sources detected'
        self.license = (release.ROOT / 'LICENSE').read_bytes()
        (self.output / release.NOTICES).write_bytes(self.notices)
        for rid in release.TARGETS:
            core = self.cores / rid / release.executable(rid); core.parent.mkdir(); core.write_bytes(machine(rid))
            self.archives(rid)
        self.checksum()

    def checksum(self):
        (self.output / 'SHA256SUMS').write_text(release.checksums(self.output), encoding='ascii', newline='\n')

    def archives(self, rid, extra_npm=False, extra_nuget=False, extra_wheel=False):
        name = release.executable(rid); binary = machine(rid)
        os_name, cpu = release.NPM_HOSTS[rid]
        entries = {'package.json': json.dumps({'name':'@agentport/connector','version':release.VER,'os':[os_name],'cpu':[cpu]}).encode(),
                   'README.md': b'readme', 'LICENSE': self.license, release.NOTICES: self.notices,
                   'dist/index.js': b'export {};', 'dist/index.d.ts': b'export {};', f'native/{rid}/{name}':binary}
        if extra_npm: entries['native/other/agentport-core'] = binary
        with tarfile.open(self.output / release.npm_archive(rid), 'w:gz') as archive:
            for path, data in entries.items():
                entry = tarfile.TarInfo('package/' + path); entry.size = len(data); entry.mode = 0o755
                archive.addfile(entry, io.BytesIO(data))
        with zipfile.ZipFile(self.output / release.nuget_archive(rid), 'w') as archive:
            for path, data in {'LICENSE':self.license, release.NOTICES:self.notices, 'lib/net8.0/AgentPort.dll':b'assembly',
                               f'runtimes/{rid}/native/{name}':binary,
                               f'AgentPort.{rid}.nuspec':f'<package><metadata><id>AgentPort.{rid}</id><version>{release.VER}</version></metadata></package>'.encode()}.items():
                archive.writestr(path, data)
            if extra_nuget: archive.writestr('runtimes/other/native/agentport-core', binary)
        info = f'agentport-{release.PY_VER}.dist-info'
        with zipfile.ZipFile(self.output / release.wheel(rid), 'w') as archive:
            entries = {'agentport/__init__.py':b'', 'agentport/__main__.py':b'', 'agentport/_doctor.py':b'', f'{info}/entry_points.txt':b'[console_scripts]\nagentport = agentport._doctor:main\n', f'agentport/bin/{name}':binary, f'{info}/METADATA':f'Version: {release.PY_VER}\n'.encode(),
                       f'{info}/WHEEL':f'Tag: py3-none-{release.TARGETS[rid]}\n'.encode(), f'{info}/RECORD':b'',
                       f'{info}/licenses/LICENSE':self.license, f'{info}/licenses/{release.NOTICES}':self.notices}
            if extra_wheel: entries['agentport/bin/extra-core'] = binary
            for path, data in entries.items():
                entry = zipfile.ZipInfo(path); entry.external_attr = 0o100755 << 16; archive.writestr(entry, data)

    def test_exactly_twelve_single_rid_archives(self):
        self.assertEqual(len([p for p in self.output.iterdir() if p.suffix in ('.whl','.tgz','.nupkg')]), 12)
        release.verify(self.output)
        (self.output / 'SHA256SUMS').unlink()
        release.verify(self.output, self.cores)

    def test_architecture_mismatch_rejected(self):
        for rid in release.TARGETS:
            with self.assertRaisesRegex(ValueError, 'missing release binary'):
                release.check_machine(rid, machine(rid)[:128])
            for other in release.TARGETS:
                if rid != other:
                    with self.subTest(rid=rid, other=other), self.assertRaises(ValueError): release.check_machine(rid, machine(other))
            with self.assertRaises(ValueError): release.check_machine(rid, b'fixture, not executable')

    def test_source_extra_and_wrong_machine_rejected(self):
        extra = self.cores / 'extra-core'; extra.write_bytes(b'bad')
        with self.assertRaises(ValueError): release.validate_cores(self.cores)
        extra.unlink()
        (self.cores / 'win-x64/agentport-core.exe').write_bytes(machine('linux-x64'))
        with self.assertRaises(ValueError): release.validate_cores(self.cores)

    def test_extra_binaries_rejected_in_each_sdk(self):
        for sdk in ['npm','nuget','wheel']:
            with self.subTest(sdk=sdk):
                self.archives('win-x64', **{'extra_' + sdk:True}); self.checksum()
                with self.assertRaises(ValueError): release.verify(self.output)
                self.archives('win-x64')

    def test_checksums_and_unexpected_files_rejected(self):
        (self.output / release.NOTICES).write_bytes(b'tampered')
        with self.assertRaisesRegex(ValueError, 'Checksum'): release.verify(self.output)
        (self.output / 'extra').write_bytes(b'')
        with self.assertRaisesRegex(ValueError, 'file set'): release.verify(self.output)

    def test_embedded_cores_match_every_signed_digest_before_installation(self):
        import hashlib
        signed = {rid: hashlib.sha256(machine(rid)).hexdigest() for rid in release.TARGETS}
        release.verify(self.output, expected_cores=signed)
        with self.assertRaisesRegex(ValueError, "signed Core inventory"):
            release.verify(self.output, expected_cores={})
        with self.assertRaisesRegex(ValueError, "signed Core inventory"):
            release.verify(self.output, expected_cores={**signed, "win-x64": None})
        for rid in signed:
            with self.subTest(rid=rid), self.assertRaisesRegex(ValueError, "Signed Core mismatch"):
                release.verify(self.output, expected_cores={**signed, rid: "a" * 64})

    def test_source_binary_must_match(self):
        core = self.cores / 'win-x64/agentport-core.exe'; core.write_bytes(core.read_bytes() + b'changed')
        (self.output / 'SHA256SUMS').unlink()
        with self.assertRaisesRegex(ValueError, 'Source mismatch'): release.verify(self.output, self.cores)


class LocalReleaseTests(unittest.TestCase):
    checksum = ReleaseTests.checksum
    archives = ReleaseTests.archives

    def setUp(self):
        ReleaseTests.setUp(self)
        for rid in release.TARGETS:
            if rid != 'win-x64':
                for name in (release.wheel(rid), release.npm_archive(rid), release.nuget_archive(rid)):
                    (self.output / name).unlink()
        (self.output / 'LICENSE').write_bytes(self.license)
        self.checksum()

    def test_complete_local_accepted_default_release_rejected(self):
        release.verify_local(self.output, 'win-x64')
        with self.assertRaisesRegex(ValueError, 'release file set'):
            release.verify(self.output)
        with self.assertRaisesRegex(ValueError, 'local file set'):
            release.verify_local(self.output, 'linux-x64')

    def test_local_rejects_missing_extra_and_tampered_files(self):
        license = self.output / 'LICENSE'
        license.write_bytes(b'tampered')
        with self.assertRaisesRegex(ValueError, 'Checksum'):
            release.verify_local(self.output, 'win-x64')
        self.checksum()
        with self.assertRaisesRegex(ValueError, 'License'):
            release.verify_local(self.output, 'win-x64')
        license.unlink()
        with self.assertRaisesRegex(ValueError, 'local file set'):
            release.verify_local(self.output, 'win-x64')
        license.write_bytes(self.license)
        (self.output / 'extra').write_bytes(b'extra')
        with self.assertRaisesRegex(ValueError, 'local file set'):
            release.verify_local(self.output, 'win-x64')

    def test_local_archive_checks_remain_strict_after_rehash(self):
        for sdk in ['npm', 'nuget', 'wheel']:
            with self.subTest(sdk=sdk):
                self.archives('win-x64', **{'extra_' + sdk: True})
                self.checksum()
                with self.assertRaises(ValueError):
                    release.verify_local(self.output, 'win-x64')
                self.archives('win-x64')

    def test_local_rejects_metadata_and_core_tampering_after_rehash(self):
        rid = 'win-x64'
        wheel = self.output / release.wheel(rid)
        for entry, replacement, expected in [
            (f'agentport-{release.PY_VER}.dist-info/METADATA', b'Version: 0.0.0\n', 'wheel version'),
            ('agentport/bin/agentport-core.exe', machine(rid) + b'changed', 'Core mismatch'),
        ]:
            with self.subTest(entry=entry):
                self.archives(rid)
                with zipfile.ZipFile(wheel) as archive:
                    entries = [(info, archive.read(info.filename)) for info in archive.infolist()]
                with zipfile.ZipFile(wheel, 'w') as archive:
                    for info, data in entries:
                        archive.writestr(info, replacement if info.filename == entry else data)
                self.checksum()
                with self.assertRaisesRegex(ValueError, expected):
                    release.verify_local(self.output, rid)
