"""Version checks for local builds, GitHub artifacts and RC proof generation."""
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'sdks'))
import package_release as release


class VersionTests(unittest.TestCase):
    def test_only_canonical_releases_or_positive_rc_numbers(self):
        for version, python in [("0.8.1", "0.8.1"), ("1.0.0-rc.1", "1.0.0rc1"),
                                ("1.2.3-rc.10", "1.2.3rc10"), ("1.2.3", "1.2.3")]:
            self.assertEqual(release.python_version(version), python)
        for ambiguous in ("1.2", "01.2.3", "0.0.01", "1.2.3rc1", "1.2.3-rc", "1.2.3-rc.0",
                          "1.2.3-rc.01", "1.2.3-rc.-1", "1.2.3-beta.1", "1.2.3+build",
                          "1.2.3-rc.1\n", "1.2.3/..", "1.2.٣", None, 1):
            with self.subTest(value=ambiguous), self.assertRaises(ValueError):
                release.python_version(ambiguous)

    def test_checked_out_versions_agree_and_drift_stops_packaging(self):
        release.validate_source_versions()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for path in ("core/Cargo.toml", "core/Cargo.lock", "sdks/python/agentport/__init__.py",
                         "sdks/typescript/package.json", "sdks/typescript/package-lock.json",
                         "sdks/dotnet/AgentPort/AgentPort.csproj", "examples/agent-sessions/Catalog.csproj"):
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / path, root / path)
            release.validate_source_versions(root)
            for path in root.rglob("*"):
                if not path.is_file():
                    continue
                source = path.read_text(encoding="utf-8")
                with self.subTest(name=path.name), self.assertRaises(ValueError):
                    current = release.PY_VER if path.suffix == ".py" else release.VER
                    path.write_text(source.replace(current, "9.9.9"), encoding="utf-8")
                    release.validate_source_versions(root)
                path.write_text(source, encoding="utf-8")
