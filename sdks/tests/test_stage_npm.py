"""Local-only tests for registry preparation. Native integration: stage_npm.py --smoke."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import stage_npm


class StageNpmTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.packages = self.root / "input"
        self.packages.mkdir()
        self.output = self.root / "output"
        self.originals = {}
        for rid, (os_name, cpu) in stage_npm.release.NPM_HOSTS.items():
            manifest = {"name": "@agentport/connector", "version": stage_npm.release.VER,
                        "type": "module", "os": [os_name], "cpu": [cpu],
                        "exports": {".": {"types": "./dist/index.d.ts", "import": "./dist/index.js"}}}
            entries = {"package.json": (json.dumps(manifest).encode(), 0o644),
                       "dist/index.js": (b"export class AgentPort {}", 0o644),
                       "dist/index.d.ts": (b"export declare class AgentPort {}", 0o644),
                       "README.md": (b"Original README", 0o644), "LICENSE": (b"MIT", 0o644),
                       stage_npm.release.NOTICES: (b"Notices", 0o644),
                       f"native/{rid}/{stage_npm.release.executable(rid)}": (b"Synthetic binary", 0o755)}
            path = self.packages / stage_npm.release.npm_archive(rid)
            stage_npm.write_archive(path, entries)
            self.originals[rid] = entries

    def test_preserves_platform_payload_and_pins_facade(self):
        before = {p.name: p.read_bytes() for p in self.packages.iterdir()}
        with patch.object(stage_npm.release, "verify") as verify:
            stage_npm.stage(self.packages, self.output)
            verify.assert_called_once_with(self.packages)
        self.assertEqual(before, {p.name: p.read_bytes() for p in self.packages.iterdir()})
        for rid, original in self.originals.items():
            staged = stage_npm.read_archive(self.output / f"agentport-connector-{rid}-{stage_npm.release.VER}.tgz")
            manifest = json.loads(staged.pop("package.json")[0])
            previous = json.loads(original["package.json"][0])
            self.assertEqual(manifest.pop("name"), "@agentport/connector-" + rid)
            previous.pop("name")
            self.assertEqual(manifest, previous)
            self.assertEqual(staged, {k: v for k, v in original.items() if k != "package.json"})
        facade = stage_npm.read_archive(self.output / f"agentport-connector-{stage_npm.release.VER}.tgz")
        manifest = json.loads(facade["package.json"][0])
        self.assertEqual(manifest["optionalDependencies"], {
            "@agentport/connector-" + rid: stage_npm.release.VER for rid in stage_npm.release.TARGETS})
        self.assertNotIn("scripts", manifest)
        self.assertNotIn("dependencies", manifest)
        self.assertNotIn("os", manifest)
        self.assertEqual(facade["dist/index.d.ts"][0], self.originals["win-x64"]["dist/index.d.ts"][0])
        self.assertEqual(len(list(self.output.glob("*.tgz"))), 5)
        self.assertEqual((self.output / "SHA256SUMS").read_text(), stage_npm.release.checksums(self.output))

    def test_failed_release_verification_writes_nothing(self):
        with patch.object(stage_npm.release, "verify", side_effect=ValueError("invalid release")):
            with self.assertRaisesRegex(ValueError, "invalid release"):
                stage_npm.stage(self.packages, self.output)
        self.assertFalse(self.output.exists())

    def test_existing_output_is_preserved(self):
        self.output.mkdir()
        marker = self.output / "keep"
        marker.write_text("unrelated")
        with patch.object(stage_npm.release, "verify"):
            with self.assertRaisesRegex(ValueError, "empty staging"):
                stage_npm.stage(self.packages, self.output)
        self.assertEqual(marker.read_text(), "unrelated")

    def test_disagreeing_declarations_rejected_before_output(self):
        rid = "linux-arm64"
        entries = self.originals[rid]
        entries["dist/index.d.ts"] = (b"different API", 0o644)
        stage_npm.write_archive(self.packages / stage_npm.release.npm_archive(rid), entries)
        with patch.object(stage_npm.release, "verify"):
            with self.assertRaisesRegex(ValueError, "declarations"):
                stage_npm.stage(self.packages, self.output)
        self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
