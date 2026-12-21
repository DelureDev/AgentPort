"""Check a verified release wheel. Only interactive confirmation can start OAuth or inference."""
import argparse
import asyncio
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import uuid

ROOT = Path(__file__).resolve().parents[1]
APP = "AgentPort release check"


def confirm(word, description):
    print(description, flush=True)
    if not sys.stdin.isatty():
        return False
    while True:
        reply = input(f"Type {word} (any case) to proceed, or press Enter to skip: ").strip()
        if not reply:
            return False
        if reply.isascii() and reply.upper() == word:
            return True
        print("Unrecognized input. Try again or press Enter to skip.", flush=True)


async def check_ultra(client, models, calls):
    model = next((m["slug"] for m in models if "ultra" in m.get("reasoningEfforts", [])), None)
    if not model:
        raise RuntimeError("ultra_unavailable")
    events = []
    calls.clear()
    print("Checking ultra", flush=True)
    prompt = ("Call local.agentport_delegate twice in the same round. Ask the first specialist "
              "for 13+16, and the second for 17+24. Return just both results in order. "
              "Use no other tools. This is a delegation integration test.")
    client.on_event(lambda e: events.append((e["type"], e["runId"])))
    answer = await client.run(prompt, model=model, reasoning_effort="ultra", max_tool_rounds=1,
                              max_tool_calls=2, timeout_ms=720000, model_timeout_ms=300000)
    if not events:
        raise RuntimeError("ultra_behavior")
    state = await client.get_run(events[0][1])
    agents = [kind for kind, _ in events if kind.startswith("agent.")]
    if (calls or "29" not in answer or "41" not in answer or answer.index("29") > answer.index("41")
            or agents != ["agent.started"] * 2 + ["agent.completed"] * 2
            or state.get("reasoningEffort") != "ultra"):
        raise RuntimeError("ultra_behavior")
    print("PASS ultra tool round and synthesis.")


async def exercise(offline, ultra=False):
    from agentport import AgentPort, AgentPortError
    profile = "manual-" + uuid.uuid4().hex
    client = AgentPort(APP, profile=profile)
    connected = False
    try:
        if (await client.get_session())["state"] != "signed-out":
            raise RuntimeError("fresh_profile")
        try:
            await client.list_models()
        except AgentPortError as error:
            if error.code != "reauth_required":
                raise
        else:
            raise RuntimeError("unexpected_access")
        print("PASS signed-out startup and model access check.")
        if offline:
            async def denied(awaitable, expected):
                try:
                    await awaitable
                except AgentPortError as error:
                    if error.code == expected:
                        return
                    raise
                raise RuntimeError("unexpected_access")
            async with AgentPort(APP, profile=profile) as other:
                await denied(other.get_session(), "profile_locked")
            await denied(client.chat("access_token=synthetic", model="offline"), "sensitive_input")
            await denied(client.chat("Hello", model="offline", timeout_ms=0), "invalid_params")
            client.register_tool("schema_test", "Local schema check",
                                 {"type": "object", "$ref": "#"}, lambda _: None)
            await denied(client.run("Test", model="offline"), "invalid_params")
            await client.clear()
            await client.resume_after_limit()
            print("PASS profile exclusion, sensitive input, invalid timeouts and schema restrictions.")
            await denied(client.recall("sample"), "memory_disabled")
            server = {"command": str(Path(sys.executable).resolve()),
                      "args": ["-I", str(ROOT / "examples" / "mcp_inventory.py")]}
            await client.configure({"memory": True, "mcpServers": {"inventory": server}})
            tools = await client.list_tools()
            if len(tools) != 1 or tools[0]["name"] != "inventory.stock" or tools[0]["permission"] != "ask":
                raise RuntimeError("mcp_discovery")
            await denied(client.call_tool("inventory.stock", {"item": "pencil"}), "permission_denied")
            approved = []
            def approve(request):
                approved.append(request["name"])
                return (request["name"] == "inventory.stock" and request["server"] == "inventory"
                        and request["arguments"] == {"item": "pencil"})
            client.on_approval(approve)
            await denied(client.call_tool("inventory.stock", {"item": "unknown"}), "arguments")
            result = await client.call_tool("inventory.stock", {"item": "pencil"})
            if approved != ["inventory.stock"] or result != {"content": [{"type": "text", "text": "12"}]}:
                raise RuntimeError("mcp_result")
            if await client.recall("sample") is not None:
                raise RuntimeError("unexpected_note")
            await client.sign_out()
            if await client.list_tools():
                raise RuntimeError("mcp_cleanup")
            print("PASS memory opt-in, MCP discovery, refusal, argument validation, approval, stock of 12 and disconnect.")
            return
        if not confirm("CONNECT", "Continue with ChatGPT in your browser at https://auth.openai.com.\n"
                       "Check the name 'AgentPort release check'. This local test requests identity, email,\n"
                       "ongoing access and permission to use your ChatGPT plan. It stores a protected local\n"
                       "session when available and signs out at the end. Never paste passwords or links here.\n"
                       "Read SECURITY.md and review usage settings at https://chatgpt.com/settings/usage."):
            print("SKIP sign-in and inference.")
            return
        connected = True
        session = await client.sign_in()
        if session["state"] != "connected":
            raise RuntimeError("plan_required")
        print("PASS delegated plan permission.")
        if session.get("warning"):
            print("WARNING", session["warning"])
            print("SKIP persistence check.")
        else:
            await client.close()
            client = AgentPort(APP, profile=profile)
            if (await client.get_session())["state"] != "connected":
                raise RuntimeError("session_reopen")
            print("PASS reopened session in another core process.")
        models = await client.list_models()
        print("PASS model catalog. Visible models:", len(models))
        # Keep the basic consent bound even if a future catalog lists Ultra first.
        for candidate in models:
            levels = [v for v in candidate.get("reasoningEfforts", []) if v != "ultra"]
            if len(levels) >= 2:
                chosen = candidate["slug"]
                first_level, second_level = levels[:2]
                break
        else:
            raise RuntimeError("effort_catalog")
        print("PASS per-model effort catalog.")
        if ultra:
            print("Also exercise two parallel Ultra specialists on synthetic tasks.\n"
                  "Ultra can consume substantially more allowance. Up to 11 total model requests.")
        if not confirm("TEST", "Send the same synthetic arithmetic prompt at two advertised reasoning levels,\n"
                       "one follow-up at provider defaults and a read-only sample tool exercise to OpenAI.\n"
                       "The basic check uses up to seven generation requests. Both checks can consume\n"
                       "your plan and extra credits if enabled. No personal files or application data are used."):
            print("SKIP generation.")
            return
        deltas = []
        client.on_text(deltas.append)
        prompt = "Remember the number 37. Reply with just 37."
        for level in (first_level, second_level):
            await client.clear()
            deltas.clear()
            first = await client.chat(prompt, model=chosen, reasoning_effort=level)
            if "37" not in first or not deltas:
                raise RuntimeError("stream")
        print("PASS identical synthetic prompt at two explicit reasoning levels.")
        second = await client.chat("Add 5 to the number I asked you to remember. Return only the result.", model=chosen)
        if "42" not in second:
            raise RuntimeError("conversation")
        print("PASS streamed responses and conversation memory.")
        await client.clear()
        calls = []
        def lookup(_):
            calls.append(True)
            return {"value": 173}
        client.register_tool("lookup_sample", "Read the sample value", {
            "type": "object", "properties": {}, "required": [], "additionalProperties": False
        }, lookup)
        starts = []
        client.on_event(lambda e: starts.append((e.get("model"), e.get("reasoningEffort")))
                        if e.get("type") == "model.started" else None)
        answer = await client.run("Use the local lookup_sample function once, then return just its value.",
                                  model=chosen, reasoning_effort=first_level)
        if len(starts) < 2 or any(pair != (chosen, first_level) for pair in starts):
            raise RuntimeError("effort_rounds")
        print("PASS fixed reasoning effort across tool rounds.")
        if len(calls) != 1 or "173" not in answer:
            raise RuntimeError("tool_behavior")
        print("PASS tool dispatch and follow-up.")
        if ultra:
            await check_ultra(client, models, calls)
    finally:
        try:
            if connected:
                try:
                    state = await client.sign_out()
                    if state.get("warning"):
                        print("WARNING", state["warning"])
                    if state["state"] != "signed-out":
                        raise RuntimeError("sign_out")
                    print("PASS local sign-out.")
                except BaseException:
                    print("Sign-out could not be confirmed. Disconnect AgentPort release check in ChatGPT settings.")
                    raise
        finally:
            await client.close()
    async with AgentPort(APP, profile=profile) as fresh:
        if (await fresh.get_session())["state"] != "signed-out":
            raise RuntimeError("persisted_sign_out")
        print("PASS signed-out state after restart.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--packages", type=Path, default=ROOT / "out/packages")
    parser.add_argument("--offline", "--simulate", action="store_true")
    parser.add_argument("--installed", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--ultra", action="store_true", help="Also test Ultra after consent")
    args = parser.parse_args()
    if args.installed:
        from agentport import AgentPortError
        try:
            asyncio.run(exercise(args.offline, args.ultra))
        except AgentPortError as error:
            print("STOP", error.code, "See docs/FAQ.md.")
            return 1
        except RuntimeError as error:
            if str(error) in {"plan_required", "fresh_profile", "unexpected_access", "session_reopen",
                              "ultra_behavior", "ultra_unavailable", "effort_catalog", "effort_rounds", "stream", "conversation", "tool_behavior", "sign_out", "persisted_sign_out",
                              "mcp_discovery", "mcp_result", "unexpected_note", "mcp_cleanup"}:
                print("CHECK", str(error))
            else:
                print("STOP local runtime error.")
            return 1
        except (KeyboardInterrupt, EOFError):
            return 130
        except Exception:
            print("STOP unexpected failure. No account data printed.")
            return 1
        return 0
    sys.path.insert(0, str(ROOT / "sdks"))
    from verify_install import host_target
    from package_release import VER
    try:
        wheel = args.packages.resolve() / f"agentport-{VER}-py3-none-{host_target()}.whl"
        digest = hashlib.sha256(wheel.read_bytes()).hexdigest()
        lines = (wheel.parent / "SHA256SUMS").read_text(encoding="ascii").splitlines()
        if [line for line in lines if line.endswith("  " + wheel.name)] != [f"{digest}  {wheel.name}"]:
            print("STOP package checksum mismatch. Obtain a matching wheel and SHA256SUMS; do not install this package.")
            return 1
    except (OSError, UnicodeError, ValueError):
        print("STOP verified host wheel or SHA256SUMS unavailable.")
        print("Build: python scripts/build_local.py --sdk python")
        print("Check: python scripts/check_live.py --offline --packages out/local")
        print("Release packages default to out/packages; use --packages DIRECTORY for another location.")
        return 1
    with tempfile.TemporaryDirectory(prefix="agentport-manual-") as directory:
        root = Path(directory)
        subprocess.run([sys.executable, "-I", "-m", "venv", root], check=True)
        python = root / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
        subprocess.run([python, "-I", "-m", "pip", "--isolated", "install", "--no-index",
                        "--no-deps", "--disable-pip-version-check", wheel], cwd=root, check=True)
        flags = ["--offline"] if args.offline else (["--ultra"] if args.ultra else [])
        return subprocess.call([python, "-I", Path(__file__).resolve(), "--installed", *flags], cwd=root)


if __name__ == "__main__":
    raise SystemExit(main())
