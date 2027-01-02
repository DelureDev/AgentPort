"""Audit only synthetic MCP dispatch markers after an installed client exits."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import mcp_smoke


class CancellationEvidenceTests(unittest.TestCase):
    def test_exact_fresh_dispatches_only(self):
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / "calls"
            for calls in (["invoked", "new-0", "new-1"], ["invoked", "new-0"],
                          ["invoked", "new-0", "new-0"], ["invoked", "new-1", "new-0"],
                          ["invoked", "invoked", "new-0", "new-1"]):
                with self.subTest(calls=calls):
                    log.write_text("\n".join(calls) + "\n", encoding="utf-8")
                    if calls == ["invoked", "new-0", "new-1"]:
                        mcp_smoke.check_dispatches(log, 2)
                    else:
                        with self.assertRaisesRegex(AssertionError, "dispatch"):
                            mcp_smoke.check_dispatches(log, 2)

    def test_fixture_records_only_bounded_markers(self):
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / "calls"
            values = ["ok", "new-0", "new-99", "old-0", "other\nnew-1", "new-1234567"]
            frames = [json.dumps({"id": i, "method": "tools/call", "params": {"arguments": {"value": value}}})
                      for i, value in enumerate(values)]
            result = subprocess.run([sys.executable, "-I", "-c", mcp_smoke._SERVER, str(log)],
                                    input="\n".join(frames) + "\n", capture_output=True,
                                    text=True, timeout=10, check=True)
            self.assertEqual(len(result.stdout.splitlines()), len(frames))
            self.assertEqual(log.read_text(encoding="utf-8").splitlines(),
                             ["invoked", "new-0", "new-99", "invoked", "invoked", "invoked"])
