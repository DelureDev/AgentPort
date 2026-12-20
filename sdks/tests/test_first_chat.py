"""Consent regression tests without sign-in, a browser or model usage."""
import asyncio
import importlib.util
from pathlib import Path
import unittest
import sys
import types
from unittest.mock import patch

SOURCE = Path(__file__).resolve().parents[2] / "examples" / "first_chat.py"

class FirstChatTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Isolate consent logic from the separately checked installed SDKs.
        spec = importlib.util.spec_from_file_location("first_chat", SOURCE)
        cls.example = importlib.util.module_from_spec(spec)
        sdk = types.ModuleType('agentport')
        sdk.AgentPort = object
        sdk.AgentPortError = type('AgentPortError', (Exception,), {})
        with patch.dict(sys.modules, {'agentport': sdk}):
            spec.loader.exec_module(cls.example)

    def test_redirected_input_cannot_consent(self):
        with patch.object(self.example.sys.stdin, "isatty", return_value=False):
            self.assertFalse(self.example.consent("Connect?"))

    def exercise(self, state, approvals):
        calls = []
        class Client:
            def __init__(self, *args, **kwargs): pass
            async def __aenter__(self): return self
            async def __aexit__(self, *args): calls.append("closed")
            async def get_session(self): return {"state": state, "warning": "Sample warning"}
            async def sign_in(self):
                calls.append("sign-in")
                return {"state": "connected"}
            def on_text(self, handler): self.handler = handler
            async def chat(self, prompt):
                calls.append(prompt)
                self.handler("suggestion")
        with patch.object(self.example, "AgentPort", Client), patch.object(self.example, "consent", side_effect=approvals), patch.object(self.example.sys, "argv", [str(SOURCE)]):
            self.assertEqual(asyncio.run(self.example.main()), 0)
        return calls

    def test_decline_before_sign_in(self):
        self.assertEqual(self.exercise("signed-out", [False]), ["closed"])

    def test_decline_after_sign_in(self):
        self.assertEqual(self.exercise("signed-out", [True, False]), ["sign-in", "closed"])

    def test_connected_still_requires_usage_consent(self):
        self.assertEqual(self.exercise("connected", [False]), ["closed"])

    def test_streams_only_after_both_consents(self):
        self.assertEqual(self.exercise("signed-out", [True, True]), ["sign-in", self.example.PROMPT, "closed"])

if __name__ == "__main__":
    unittest.main()

