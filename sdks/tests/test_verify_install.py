"""Read-only verifier selection tests; no core launch or real profile access."""
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import Mock

spec = importlib.util.spec_from_file_location('verify_install', Path(__file__).parents[1] / 'verify_install.py')
verify = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verify)


class SelectionTests(unittest.TestCase):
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
