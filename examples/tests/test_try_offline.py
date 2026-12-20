"""Run with the installed SDK. Only the terminal input is simulated."""
import asyncio
import importlib.util
import io
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

source = Path(__file__).resolve().parents[1] / "try_offline.py"
spec = importlib.util.spec_from_file_location("try_offline", source)
demo = importlib.util.module_from_spec(spec)
spec.loader.exec_module(demo)


class OfflineDemoTests(unittest.TestCase):
    def test_redirected_approval_cannot_start_the_tool(self):
        for stdin, stdout in [(False, False), (False, True), (True, False)]:
            with self.subTest(stdin=stdin, stdout=stdout), \
                    patch.object(sys.stdin, "isatty", return_value=stdin), \
                    patch.object(sys.stdout, "isatty", return_value=stdout), \
                    patch.object(demo, "AgentPort") as sdk, patch("builtins.input") as ask:
                asyncio.run(demo.main())
                ask.assert_not_called()
                sdk.assert_not_called()

    def test_unexpected_operations_are_never_offered(self):
        args = {"server": "inventory", "name": "inventory.stock", "arguments": {"item": "pen"}}
        with patch.object(demo, "read_choice", return_value="y") as choose:
            for replacement in [
                {"name": "inventory.write"}, {"server": "other"},
                {"arguments": {"item": "pencil"}}, {"arguments": {"item": "pen", "extra": 1}},
            ]:
                self.assertFalse(demo.approve({**args, **replacement}, "pen"))
            choose.assert_not_called()

    def test_real_inventory_and_separate_decisions(self):
        replies = ["book", "pencil", "n", "pencil", "y", "pen", "", "pen", "y", ""]
        output = io.StringIO()
        with patch("sys.stdout", output), patch.object(output, "isatty", return_value=True), \
                patch.object(sys.stdin, "isatty", return_value=True), \
                patch("builtins.input", side_effect=replies) as ask:
            asyncio.run(demo.main())
        self.assertEqual(ask.call_count, len(replies))
        self.assertEqual(output.getvalue().splitlines(), [
            "Sample inventory  /  Local data only",
            "Signed out. No ChatGPT requests.",
            "Type pencil or pen.",
            "Declined. The tool did not run.",
            "In stock: 12 pencils.",
            "Declined. The tool did not run.",
            "In stock: 4 pens.",
            "Inventory disconnected. Still signed out.",
        ])
