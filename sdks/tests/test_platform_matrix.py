"""No remote service, account, registry, release key or native execution."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import check_compat
import check_previous


class PlatformMatrixTests(unittest.TestCase):
    def test_only_fixed_prior_host_files_are_downloaded_and_removed(self):
        for rid, tag in check_compat.packages.TARGETS.items():
            seen = {}
            def fake(url, limit):
                self.assertTrue(url.startswith("https://github.com/DelureDev/AgentPort/releases/download/v0.8.1/"))
                leaf = url.rsplit("/", 1)[1]
                self.assertNotIn(leaf, seen)
                seen[leaf] = limit
                return ("data:" + leaf).encode("ascii")

            expected = {"agentport-release.json": 65536, "agentport-release.sig": 4096,
                        "SHA256SUMS": 32768, f"agentport-0.8.1-py3-none-{tag}.whl": 128 << 20,
                        f"agentport-connector-0.8.1-{rid}.tgz": 128 << 20,
                        f"AgentPort.{rid}.0.8.1.nupkg": 128 << 20}
            def verify(root, local):
                self.assertEqual(local, ROOT / "out/local")
                self.assertEqual(seen, expected)
                for name in expected:
                    parent = "proofs" if name.startswith("agentport-release.") else "packages"
                    self.assertEqual((root / parent / name).read_bytes(), ("data:" + name).encode("ascii"))

            with self.subTest(rid=rid), patch.object(check_compat, "host_rid", return_value=rid), \
                    patch.object(check_previous, "fetch", side_effect=fake), \
                    patch.object(check_compat, "check", side_effect=verify) as verify_call:
                check_previous.main()
                verify_call.assert_called_once()
                self.assertFalse(verify_call.call_args.args[0].exists())

    def test_failed_download_stops_before_verification(self):
        with patch.object(check_previous, "fetch", side_effect=[b"partial", OSError("no signature")]), \
                patch.object(check_compat, "check") as check:
            with self.assertRaises(OSError):
                check_previous.main()
            check.assert_not_called()

    def test_untrusted_downloads_fail_before_execution(self):
        with patch.object(check_previous, "fetch", return_value=b"untrusted"), \
                patch.object(check_compat.packages, "verify_local") as candidate, \
                patch.object(check_compat.shutil, "which", side_effect=lambda name: "node" if name == "node" else "unused"):
            with self.assertRaisesRegex(RuntimeError, "Compatibility subprocess failed"):
                check_previous.main()
            candidate.assert_not_called()

    def test_pr_uses_ephemeral_builds_and_preserves_release_gate(self):
        text = (ROOT / ".github/workflows/native.yml").read_text(encoding="utf-8")
        self.assertIn("contents: read", text)
        self.assertNotIn("contents: write", text)
        self.assertEqual(text.count("uses: actions/upload-artifact@"), 1)
        gate, upload = text.split("      - name: Save binaries only for authorized release builds")
        self.assertIn("github.event_name == 'workflow_dispatch'", upload)
        self.assertIn("inputs.upload && github.actor == github.repository_owner", upload)
        self.assertIn("refs/heads/main", upload)
        self.assertIn("release.yml@refs/heads/main", upload)
        self.assertIn("if: github.event_name == 'pull_request'", gate)
        for part in ["core", "sdks", "scripts", "examples", "global.json", ".github/workflows/native.yml"]:
            self.assertIn(part, gate.split("git diff --quiet", 1)[1].split("then", 1)[0])
        for command in ["python scripts/build_local.py --sdk all",
                        "python sdks/verify_install.py --local --agent --runtime-stress --mcp-interop out/local",
                        "python scripts/check_live.py --offline --packages out/local",
                        "python sdks/stage_python.py out/local out/python-registry --local --smoke",
                        "python scripts/check_previous.py", "python scripts/check_upgrade.py"]:
            self.assertIn(command, gate)
        self.assertNotIn("--inference", gate)
        self.assertNotIn("--connect", gate)
        self.assertNotIn("secrets.", gate)
        self.assertNotIn("upload-artifact", gate)
