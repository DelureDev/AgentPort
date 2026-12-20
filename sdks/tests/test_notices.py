"""Synthetic notices tests; never fetch sources or compile native code."""
import importlib.util
from pathlib import Path
import tempfile
import unittest
from collections import defaultdict
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('notices', Path(__file__).parents[1] / 'notices.py')
notices = importlib.util.module_from_spec(spec)
spec.loader.exec_module(notices)


class NoticeTests(unittest.TestCase):
    def fixture(self):
        temporary_root = Path(__file__).parents[1] / 'python/.validation'
        temporary_root.mkdir(exist_ok=True)
        context = tempfile.TemporaryDirectory(dir=temporary_root)
        self.addCleanup(context.cleanup)
        return Path(context.name)

    def package(self, root, name='fixture'):
        return {'id': name, 'name': name, 'version': '1.0.0', 'manifest_path': str(root/'Cargo.toml'), 'license': 'MIT', 'license_file': None, 'source': 'registry+fixture'}

    def test_nested_notices_deduplicate_but_keep_every_origin(self):
        root = self.fixture()
        (root/'vendor').mkdir()
        (root/'LICENSE').write_text('Shared license\n', encoding='utf8')
        (root/'vendor/COPYING').write_text('Shared license\n', encoding='utf8')
        (root/'NOTICE.txt').write_text('Required notice\n', encoding='utf8')
        (root/'THIRD_PARTY_NOTICES.md').write_text('Additional bundled notice', encoding='utf8')
        package = self.package(root)
        document, missing = notices.generate([package], defaultdict(set), defaultdict(set))
        self.assertEqual(missing, [])
        self.assertEqual(document.count('\nShared license\n'), 1)
        self.assertIn('`LICENSE`', document)
        self.assertIn('`vendor/COPYING`', document)
        self.assertIn('Required notice', document)
        self.assertIn('Additional bundled notice', document)
        self.assertEqual(document, notices.generate([package], defaultdict(set), defaultdict(set))[0])

    def test_missing_license_is_reported_without_invention(self):
        root = self.fixture()
        package = self.package(root)
        document, missing = notices.generate([package], defaultdict(set), defaultdict(set))
        self.assertEqual(len(missing), 1)
        self.assertIn('SPDX: MIT', missing[0])
        self.assertNotIn('Permission is hereby granted', document)

    def test_declared_unconventional_license_and_fences(self):
        root = self.fixture()
        (root/'legal.txt').write_text('Legal ``` content', encoding='utf8')
        package = self.package(root)
        package['license_file'] = 'legal.txt'
        document, missing = notices.generate([package], defaultdict(set), defaultdict(set))
        self.assertEqual(missing, [])
        self.assertIn('````text', document)

    def test_vendored_dbus_copying_and_library_headers(self):
        root = self.fixture()
        library = root/'vendor/dbus/dbus'
        library.mkdir(parents=True)
        (root/'LICENSE').write_text('Wrapper MIT license', encoding='utf8')
        (root/'vendor/dbus/COPYING').write_text('DBus dual license text', encoding='utf8')
        (library/'dbus.c').write_text('/* Copyright Owner\nLibrary license */\nint x;', encoding='utf8')
        package = self.package(root, 'libdbus-sys')
        document, missing = notices.generate([package], defaultdict(set), {'libdbus-sys': {'vendored'}})
        self.assertEqual(missing, [])
        self.assertIn('DBus dual license text', document)
        self.assertIn('Copyright Owner', document)
        self.assertIn('(library source header)', document)
        self.assertNotIn('int x;', document)

    def test_dependency_union_uses_normal_edges_on_all_four_targets(self):
        root = {'id': 'root', 'name': 'core', 'version': '0.2.0'}
        common = {'id': 'common', 'name': 'common', 'version': '1.0.0'}
        dev = {'id': 'dev', 'name': 'dev', 'version': '1.0.0'}
        calls = []
        def cargo(_manifest, *args):
            calls.append(args)
            if args[0] == 'metadata':
                import json
                return json.dumps({'workspace_members': ['root'], 'packages': [root, common, dev], 'resolve': {'nodes': []}})
            return 'core v0.2.0 (path)\ncommon v1.0.0\ncommon v1.0.0 (*)\n'
        with patch.object(notices, 'cargo', cargo):
            packages, targets, _ = notices.dependency_union(Path('Cargo.toml'))
        self.assertEqual([p['id'] for p in packages], ['common'])
        self.assertEqual(targets['common'], set(notices.TARGETS))
        trees = [args for args in calls if args[0] == 'tree']
        self.assertEqual(len(trees), 4)
        self.assertTrue(all(args[1:3] == ('--edges', 'normal') for args in trees))
    def audited_fixture(self):
        import json
        import shutil
        root = self.fixture()
        directory = root/'supplements'
        directory.mkdir()
        entry = next(item for item in json.loads((notices.SUPPLEMENTS/'index.json').read_text(encoding='utf8')) if item['name'] == 'uuid-simd')
        (directory/'index.json').write_text(json.dumps([entry]), encoding='utf8')
        for record in entry['files']:
            shutil.copyfile(notices.SUPPLEMENTS/record['file'], directory/record['file'])
        (root/'.cargo_vcs_info.json').write_text(json.dumps({'git': {'sha1': entry['revision']}, 'path_in_vcs': entry['path_in_vcs']}), encoding='utf8')
        package = self.package(root, entry['name'])
        package.update(version=entry['version'], repository=entry['repository'], license=entry['license'])
        return root, directory, entry, package

    def test_pinned_supplement_verifies_bytes_and_reports_source(self):
        _root, directory, entry, package = self.audited_fixture()
        texts = notices.supplement_texts(package, directory)
        self.assertEqual(len(texts), 1)
        self.assertIn(entry['files'][0]['url'], texts[0][0])
        self.assertIn(entry['files'][0]['sha256'], texts[0][0])
        self.assertIn('Copyright (c) 2021 Nugine', texts[0][1])
        package['version'] = 'future-version'
        self.assertEqual(notices.supplement_texts(package, directory), [])

    def test_modified_supplement_is_rejected(self):
        _root, directory, entry, package = self.audited_fixture()
        (directory/entry['files'][0]['file']).write_text('tampered', encoding='utf8')
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            notices.supplement_texts(package, directory)

    def test_wrong_archive_revision_is_rejected(self):
        root, directory, _entry, package = self.audited_fixture()
        (root/'.cargo_vcs_info.json').write_text('{"git":{"sha1":"wrong"},"path_in_vcs":"crates/uuid-simd"}', encoding='utf8')
        with self.assertRaisesRegex(ValueError, 'provenance'):
            notices.supplement_texts(package, directory)

    def test_failed_supplement_keeps_generation_failing_closed(self):
        _root, _directory, _entry, package = self.audited_fixture()
        with patch.object(notices, 'supplement_texts', side_effect=ValueError('bad audited source')):
            _document, missing = notices.generate([package], defaultdict(set), defaultdict(set))
        self.assertTrue(any('invalid audited supplement' in item for item in missing))
        self.assertTrue(any('no packaged license' in item for item in missing))
