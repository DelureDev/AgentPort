"""Offline demo checks: fake SDK only; no provider, sign-in or MCP execution."""
import argparse
import asyncio
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
if importlib.util.find_spec("agentport") is None:
    sys.path.insert(0, str(ROOT / "sdks" / "python"))
spec = importlib.util.spec_from_file_location("agent_run", ROOT / "examples" / "agent_run.py")
demo = importlib.util.module_from_spec(spec)
spec.loader.exec_module(demo)


async def no_lines():
    if False:
        yield ""


class Fake:
    def __init__(self, *args, **kwargs):
        self.calls = []
        self.state = {"runId": "r1", "resumable": True, "recovery": "resume", "calls": []}
    async def __aenter__(self): return self
    async def __aexit__(self, *args): pass
    def on_event(self, handler): self.event = handler; return self
    def on_approval(self, handler): self.approval = handler; return self
    async def get_run(self, run_id): return self.state
    async def list_runs(self): self.calls.append("list"); return [self.state]
    async def get_session(self): return {"state": "signed-out"}
    async def run(self, prompt, **options):
        self.calls.append((prompt, options))
        self.event({"type": "run.started", "seq": 1, "runId": "r1"})
        return "12 pencils, 4 pens"
    async def resume(self, run_id, **options): self.calls.append((run_id, options)); return "resumed"
    async def pause(self, run_id): self.calls.append(("pause", run_id)); return {"status": "paused"}
    async def cancel(self, run_id): self.calls.append(("cancel", run_id)); return {"status": "cancelled"}


def args(action="run"):
    return argparse.Namespace(action=action, run_id="r1", rounds=20, calls=64,
                              timeout_ms=600000, model="fake", reasoning_effort=None, prompt="synthetic task")


class Tests(unittest.IsolatedAsyncioTestCase):
    async def test_member_grants_require_exact_cli_authorization_before_client(self):
        plan = {"maxDepth": 1, "maxRepeatedCalls": 0, "stages": [[{
            "name": "stock", "instructions": "Read synthetic stock", "tools": ["inventory.stock"],
            "budget": {"maxModelCalls": 2, "maxToolCalls": 1}}]]}
        with tempfile.TemporaryDirectory() as root:
            file = Path(root) / "team.json"
            file.write_text(json.dumps(plan), encoding="utf-8")
            base = ["run", "--sample", "--model", "fake", "--team", str(file)]
            for grants in ([], ["--grant", "other=inventory.stock"],
                           ["--grant", "stock=inventory.stock", "--grant", "stock=local.write"],
                           ["--grant", "stock=inventory.stock", "--grant", "stock=inventory.stock"]):
                with self.assertRaises(SystemExit):
                    await demo.main(base + grants, lambda *a, **k: self.fail("client created before authorization"), no_lines)
            parsed = demo.parser().parse_args(base + ["--grant", "stock=inventory.stock"])
            demo.authorize_grants(parsed, demo.parser())
            self.assertEqual(parsed.team, plan)
            for tools in ([], [f"local.tool{i}" for i in range(65)]):
                plan["stages"][0][0]["tools"] = tools
                file.write_text(json.dumps(plan), encoding="utf-8")
                with self.assertRaises(SystemExit):
                    await demo.main(base + [flag for tool in tools for flag in ("--grant", "stock=" + tool)],
                                    lambda *a, **k: self.fail("client created before validation"), no_lines)

    async def test_team_controls_are_validated_without_echoing_plan(self):
        plan = {"stages": [[{"name": "reader", "instructions": "private instructions"}]]}
        invalid = [{**plan, "maxDepth": value} for value in (0, 9, True, 1.5)]
        invalid += [{**plan, "maxRepeatedCalls": value} for value in (-1, 513, True)]
        invalid += [{**plan, "stages": plan["stages"] * 2, "maxDepth": 1}]
        for field in ("maxModelCalls", "maxToolCalls", "maxToolRounds", "maxTokens", "maxContextBytes", "maxToolResultBytes"):
            invalid.append({"stages": [[{**plan["stages"][0][0], "budget": {field: 0}}]]})
        invalid += [{"stages": [[{**plan["stages"][0][0], "tools": tools}]]}
                    for tools in ([], [f"local.tool{i}" for i in range(65)])]
        invalid += [{"stages": [[{**plan["stages"][0][0], "tools": [tool]}]]}
                    for tool in ("*", "inventory.*", "local.bad.name", "s" * 33 + ".stock")]
        invalid += [{"stages": [[{**plan["stages"][0][0], "budget": {field: value}}]]}
                    for field, value in (("maxModelCalls", 513), ("maxToolCalls", 513), ("maxToolRounds", 513),
                                         ("maxTokens", 1000000001), ("maxContextBytes", 8388609),
                                         ("maxToolResultBytes", 1048577))]
        with tempfile.TemporaryDirectory() as root:
            file = Path(root) / "team.json"
            for value in invalid:
                file.write_text(json.dumps(value), encoding="utf-8")
                with self.assertRaises(argparse.ArgumentTypeError) as fault:
                    demo.load_team(file)
                self.assertNotIn("private instructions", str(fault.exception))

    async def test_approval_actor_and_call_id_without_private_metadata(self):
        output = []
        view = demo.Demo(Fake(), sample=True, output=output.append)
        request = dict(server="inventory", name="inventory.stock", provider="chatgpt",
                       arguments={"item": "pen"}, agent="reader", callId="c1", private="secret")
        pending = asyncio.create_task(view.approve(request))
        await asyncio.sleep(0)
        self.assertEqual(output[-1]["request"]["agent"], "reader")
        self.assertEqual(output[-1]["request"]["callId"], "c1")
        self.assertNotIn("private", output[-1]["request"])
        view.pending["1"].set_result(False)
        self.assertFalse(await pending)
        view.event({"type": "tool.started", "agent": "reader", "callId": "c1", "arguments": "private"})
        self.assertEqual(output[-1], {"type": "tool.started", "agent": "reader", "callId": "c1"})

    async def test_member_named_coordinator_is_distinct_from_coordinator(self):
        output = []
        view = demo.Demo(Fake(), sample=True, output=output.append)
        for token, actor, role in (("1", {"agent": "coordinator"}, "member"), ("2", {}, "coordinator")):
            request = dict(server="inventory", name="inventory.stock", provider="chatgpt",
                           arguments={"item": "pen"}, callId="c" + token, **actor)
            pending = asyncio.create_task(view.approve(request))
            await asyncio.sleep(0)
            shown = output[-1]["request"]
            self.assertEqual(shown["role"], role)
            self.assertEqual(shown.get("agent"), actor.get("agent"))
            view.pending[token].set_result(False)
            self.assertFalse(await pending)

    async def test_resume_shows_stored_grants_without_private_outputs(self):
        client, output = Fake(), []
        client.state["team"] = {"stages": [[{"name": "reader", "tools": ["inventory.stock"],
                                                "instructions": "private", "output": "private"}]]}
        self.assertEqual(await demo.Demo(client, output=output.append).execute(args("resume"), no_lines()), 0)
        self.assertIn({"memberGrants": [{"agent": "reader", "tools": ["inventory.stock"]}],
                       "notice": "Stored grants remain unchanged; each tool call still requires approval."}, output)
        self.assertNotIn("private", str(output))

    async def test_tool_plan_run_and_resume_inspection_before_configuration(self):
        from unittest.mock import patch
        output = []
        class Connected(Fake):
            async def get_session(self): return {"state": "connected"}
            async def configure(self, config):
                self.calls.append("configure")
                if self.state.get("team"):
                    self_test.assertTrue(any("memberGrants" in entry for entry in output))
            async def list_tools(self): return [{"name": "inventory.stock", "permission": "ask"}]
        self_test = self
        client = Connected()
        with patch.object(demo, "show", side_effect=output.append):
            self.assertEqual(await demo.main(["run", "--sample", "--model", "fake", "--team",
                str(ROOT / "examples/team-tools.json"), "--grant", "pencil_reader=inventory.stock",
                "--grant", "pen_reader=inventory.stock"], lambda *a, **k: client, no_lines), 0)
            self.assertEqual(client.calls[1][1]["team"], demo.load_team(ROOT / "examples/team-tools.json"))
            self.assertEqual(next(row for row in output if "memberGrants" in row)["maxRepeatedCalls"], 1)
            client.calls.clear()
            output.clear()
            self.assertEqual(await demo.main(["run", "--sample", "--model", "fake", "--team",
                str(ROOT / "examples/team.json")], lambda *a, **k: client, no_lines), 0)
            self.assertNotIn("maxRepeatedCalls", next(row for row in output if "memberGrants" in row))
            client.calls.clear()
            output.clear()
            with tempfile.TemporaryDirectory() as root:
                file = Path(root) / "grants.json"
                file.write_text(json.dumps({"stages": [[{"name": "reader", "instructions": "Read stock",
                                                         "tools": ["inventory.stock"]}]]}), encoding="utf-8")
                self.assertEqual(await demo.main(["run", "--sample", "--model", "fake", "--team", str(file),
                    "--grant", "reader=inventory.stock"], lambda *a, **k: client, no_lines), 0)
                self.assertEqual(next(row for row in output if "memberGrants" in row)["maxRepeatedCalls"], 0)
            client.calls.clear()
            output.clear()
            client.state["team"] = {"stages": [[{"name": "reader", "tools": ["inventory.stock"]}]]}
            self.assertEqual(await demo.main(["resume", "r1", "--sample"], lambda *a, **k: client, no_lines), 0)
            self.assertEqual(client.calls[0], "configure")
            self.assertNotIn("team", client.calls[1][1])
            client.calls.clear()
            client.state.update(recovery="verify_operation", calls=[{"state": "unknown"}])
            self.assertEqual(await demo.main(["resume", "r1", "--sample"], lambda *a, **k: client, no_lines), 2)
            self.assertEqual(client.calls, [])
        for extra in (["--grant", "reader=inventory.stock"], ["--team", str(ROOT / "examples/team.json")]):
            with self.assertRaises(SystemExit):
                demo.parser().parse_args(["resume", "r1", "--sample", *extra])

    async def test_staged_team_and_safe_progress(self):
        client, output = Fake(), []
        config = demo.parser().parse_args(["run", "--sample", "--model", "fake", "--team",
                                           str(ROOT / "examples/team.json")])
        view = demo.Demo(client, output=output.append)
        self.assertEqual(await view.execute(config, no_lines()), 0)
        self.assertEqual([[a["name"] for a in s] for s in client.calls[0][1]["team"]["stages"]],
                         [["analyst", "critic"], ["reviewer"]])
        view.event({"type": "agent.completed", "stage": 2, "name": "reviewer", "output": "private"})
        self.assertEqual(output[-1], {"type": "agent.completed", "stage": 2, "name": "reviewer"})

    async def test_invalid_team_file_is_not_printed(self):
        import tempfile
        with tempfile.TemporaryDirectory() as root:
            file = Path(root) / "plan.json"
            for value in (b'private-invalid', b'null', b'{"stages":[]}', b"x" * (1024 * 1024 + 1)):
                file.write_bytes(value)
                with self.assertRaises(argparse.ArgumentTypeError) as fault:
                    demo.load_team(file)
                self.assertNotIn("private-invalid", str(fault.exception))

    async def test_special_modes_and_limits(self):
        for action in ("run", "resume"):
            client = Fake()
            extra = (["--model", "m", "--reasoning-effort", "ultra"] if action == "run"
                     else ["r1"])
            config = demo.parser().parse_args([action, "--sample", "--timeout-ms", "86400000",
                "--rounds", "512", "--calls", "512", "--model-timeout-ms", "3600000",
                "--max-stagnant-rounds", "0", *extra])
            self.assertEqual(await demo.Demo(client, output=lambda _:None).execute(config, no_lines()), 0)
            sent = client.calls[0][1]
            self.assertEqual(sent["model_timeout_ms"], 3600000)
            self.assertEqual(sent["max_stagnant_rounds"], 0)
            self.assertEqual(sent["max_tool_rounds"], 512)

    async def test_real_progress_final_and_budget_forwarding(self):
        client = Fake(); output = []
        self.assertEqual(await demo.Demo(client, output=output.append).execute(args(), no_lines()), 0)
        self.assertEqual(output[0]["type"], "run.started")
        self.assertEqual(output[-1]["finalAnswer"], "12 pencils, 4 pens")
        self.assertEqual(client.calls[0][1], dict(model="fake", persist=True,
            max_tool_rounds=20, max_tool_calls=64, timeout_ms=600000))

    async def test_usage_and_budget_options(self):
        for action in ("run", "resume"):
            client = Fake()
            config = args(action)
            config.max_tokens, config.context_window_tokens, config.auto_compact = 4000, 1000, True
            output = []
            view = demo.Demo(client, output=output.append)
            self.assertEqual(await view.execute(config, no_lines()), 0)
            options = client.calls[-1][1]
            self.assertEqual((options["max_tokens"], options["context_window_tokens"], options["auto_compact"]),
                             (4000, 1000, True))
            view.event({"type":"usage.updated","usage":{"maxTokens":4000},"internal":"hidden"})
            self.assertEqual(output[-1], {"type":"usage.updated","usage":{"maxTokens":4000}})

    async def test_explicit_effort_and_visible_model_event(self):
        client = Fake()
        config = args()
        config.reasoning_effort = "medium"
        output = []
        view = demo.Demo(client, output=output.append)
        self.assertEqual(await view.execute(config, no_lines()), 0)
        self.assertEqual(client.calls[0][1]["reasoning_effort"], "medium")
        view.event({"type":"model.started","model":"fake","reasoningEffort":"medium","internal":"hidden"})
        self.assertEqual(output[-1], {"type":"model.started","model":"fake","reasoningEffort":"medium"})

    async def test_restart_resume_and_unknown_refusal(self):
        client = Fake(); output = []
        self.assertEqual(await demo.Demo(client, output=output.append).execute(args("resume"), no_lines()), 0)
        self.assertEqual(client.calls[0][0], "r1")
        self.assertNotIn("model", client.calls[0][1])
        self.assertNotIn("reasoning_effort", client.calls[0][1])
        for state in ("unknown", "sent"):
            client.calls.clear(); client.state["calls"] = [{"state": state}]
            self.assertEqual(await demo.Demo(client, output=output.append).execute(args("resume"), no_lines()), 2)
            self.assertEqual(client.calls, [])
        client.state.update(calls=[], recovery="verify_operation")
        self.assertEqual(await demo.Demo(client, output=output.append).execute(args("resume"), no_lines()), 2)
        self.assertEqual(client.calls, [])

    async def test_approval_is_exact_single_use_and_controls_cooperate(self):
        client = Fake(); output = []
        view = demo.Demo(client, sample=True, output=output.append)
        request = dict(server="inventory", name="inventory.stock", provider="chatgpt", arguments={"item": "pencil"})
        self.assertFalse(await view.approve({**request, "arguments": {"item": "pencil", "write": True}}))
        pending = asyncio.create_task(view.approve(request))
        await asyncio.sleep(0)
        view.event({"runId": "r1", "type": "run.started", "seq": 1})
        async def commands():
            for line in ("approve 999", "approve 1", "approve 1", "pause", "cancel"):
                yield line
        await view.commands(commands())
        self.assertTrue(await pending)
        self.assertEqual(client.calls, [("pause", "r1"), ("cancel", "r1")])
        self.assertFalse(await view.approve(request))  # EOF fails closed

    async def test_signed_out_and_list_do_not_send_or_sign_in(self):
        client = Fake()
        self.assertEqual(await demo.main(["run", "--sample", "--model", "fake"], lambda *a, **k: client, no_lines), 2)
        self.assertEqual(client.calls, [])
        self.assertEqual(await demo.main(["list"], lambda *a, **k: client), 0)
        self.assertEqual(client.calls, ["list"])

    async def test_no_redirected_consent(self):
        from unittest.mock import patch
        client = Fake()
        with patch.object(sys.stdin, "isatty", return_value=False):
            for args_ in (["connect"], ["run", "--sample", "--model", "fake"], ["resume", "r1", "--sample"]):
                self.assertEqual(await demo.main(args_, lambda *a, **k: client), 2)
        self.assertEqual(client.calls, [])

    async def test_structured_terminal_error(self):
        class Paused(Fake):
            async def run(self, *a, **kw):
                raise demo.AgentPortError("paused", {"runId": "r1", "resumable": True})
        output = []
        self.assertEqual(await demo.Demo(Paused(), output=output.append).execute(args(), no_lines()), 2)
        self.assertEqual(output[-1]["data"]["runId"], "r1")

    async def test_sample_configuration_and_allow_refusal(self):
        class Connected(Fake):
            allowed = False
            async def get_session(self): return {"state": "connected"}
            async def configure(self, config): self.config = config
            async def list_tools(self): return [{"name": "inventory.stock", "permission": "allow" if self.allowed else "ask"}]
        client = Connected()
        self.assertEqual(await demo.main(["run", "--sample", "--model", "fake"],
            lambda *a, **k: client, no_lines), 0)
        self.assertEqual(client.config["permissions"], {"inventory.stock": "ask"})
        self.assertEqual(client.config["mcpServers"]["inventory"]["args"][0], "-I")
        client.calls.clear(); client.allowed = True
        self.assertEqual(await demo.main(["run", "--sample", "--model", "fake"],
            lambda *a, **k: client, no_lines), 2)
        self.assertEqual(client.calls, [])


if __name__ == "__main__": unittest.main()
