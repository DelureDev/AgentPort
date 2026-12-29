"""Interactive agent tech demo. Requires the AgentPort 0.8.1 SDK and its bundled core."""
import argparse
import asyncio
import json
import os
import re
from pathlib import Path
import sys
import threading

from agentport import AgentPort, AgentPortError

APP = "Agent run demo"
PROMPT = ("Check synthetic pencil and pen stock using inventory.stock. Compare the "
          "quantities, check the lower-stock item again, and report a concise final answer.")


def show(value):
    # Escape terminal control characters from external descriptions/results.
    if isinstance(value, dict) and "seq" in value:
        kind = value.get("type", "")
        if kind == "model.text_delta":
            return  # the authoritative final answer is printed once
        if kind == "usage.updated":
            report = value["usage"]
            totals, context = report["totals"], report["context"]
            pct = context["percent"]
            fill = f"~{pct:.1f}%" if pct is not None else "unknown window"
            print(f"  Tokens reported {totals['totalTokens']}  "
                  f"(in {totals['inputTokens']}, out {totals['outputTokens']}, "
                  f"cached {totals['cachedInputTokens'] if totals['cachedInputTokens'] is not None else '?'})  "
                  f"context {fill}  remaining {report['remainingTokens'] if report['remainingTokens'] is not None else '?'}  "
                  f"{json.dumps(report['warnings'])}", flush=True)
            return
        mark = {"tool.started": ">", "tool.completed": "+", "tool.failed": "!",
                "tool.denied": "-", "tool.approval_required": "?"}.get(kind, " ")
        budget = value.get("budget", {})
        # Never interpolate untrusted provider call IDs directly into a terminal.
        details = json.dumps({k: value[k] for k in ("name", "agent", "stage", "callId", "error", "model", "reasoningEffort") if k in value})
        print(f"{mark} {value['seq']:>4}   round {value.get('round', '-'):>2}   {kind:<24} "
              f"{budget.get('callsRemaining', 0):>2} calls left   {details}", flush=True)
        if kind in ("run.started", "run.resumed"):
            print("Run", json.dumps(value["runId"]), flush=True)
        return
    # Keep Unicode text legible while escaping C1 controls and bidi overrides.
    text = json.dumps(value, ensure_ascii=False, indent=2)
    print("".join(c if c.isprintable() or c == "\n" else ascii(c)[1:-1] for c in text), flush=True)


async def console_lines():
    """A daemon input reader never holds up shutdown when a run finishes."""
    loop = asyncio.get_running_loop()
    queue = asyncio.Queue()

    def read():
        # A separate descriptor avoids holding Python's stdin lock at shutdown.
        try:
            with os.fdopen(os.dup(sys.stdin.fileno()), encoding=sys.stdin.encoding) as source:
                for line in source:
                    loop.call_soon_threadsafe(queue.put_nowait, line.strip())
        except (OSError, RuntimeError, UnicodeError):
            pass
        finally:
            try:
                loop.call_soon_threadsafe(queue.put_nowait, None)
            except RuntimeError:
                pass

    threading.Thread(target=read, daemon=True).start()
    while True:
        line = await queue.get()
        if line is None:
            return
        yield line


class Demo:
    def __init__(self, client, sample=False, output=None):
        self.client, self.sample = client, sample
        self.output = output if output is not None else show
        self.run_id = None
        self.pending = {}
        self.next_approval = 0
        self.input_closed = False

    def recovery(self, state):
        self.output({k: state[k] for k in ("runId", "status", "reason", "resumable", "recovery") if k in state})
        self.output({"memberGrants": member_grants(state.get("team")),
                     "notice": "Stored grants remain unchanged; each tool call still requires approval."})
        if (not state.get("resumable") or state.get("recovery") == "verify_operation" or
            any(c.get("state") in ("unknown", "sent") for c in state.get("calls", []))):
            self.output({"refused": "Recovery requires external verification; no automatic retry.",
                         "runId": state.get("runId")})
            return False
        return True

    def event(self, event):
        self.run_id = event.get("runId", self.run_id)
        # Render only observed progress, never model reasoning or tool payloads.
        self.output({k: event[k] for k in (
            "runId", "seq", "type", "round", "stage", "callId", "agent", "server", "name",
            "description", "timestampMs", "durationMs", "status", "budget", "error", "model", "reasoningEffort", "usage"
        ) if k in event})

    async def approve(self, request):
        if self.input_closed:
            return False
        if self.sample and not (
            request.get("server") == "inventory" and
            request.get("name") == "inventory.stock" and
            request.get("provider") == "chatgpt" and
            request.get("arguments") in ({"item": "pencil"}, {"item": "pen"})
        ):
            return False
        self.next_approval += 1
        token = str(self.next_approval)
        future = asyncio.get_running_loop().create_future()
        self.pending[token] = future
        # Only approval fields are public; providers may attach private metadata.
        public = {k: request[k] for k in ("server", "name", "provider", "arguments", "callId") if k in request}
        public["role"] = "member" if "agent" in request else "coordinator"
        if "agent" in request:
            public["agent"] = request["agent"]
        self.output({"approval": token, "request": public,
                     "decision": f"Type approve {token} or deny {token}; this exact call only."})
        try:
            return await future
        finally:
            self.pending.pop(token, None)

    async def commands(self, lines):
        try:
            async for line in lines:
                words = line.split()
                if len(words) == 2 and words[0] in ("approve", "deny"):
                    future = self.pending.get(words[1])
                    if future is not None and not future.done():
                        future.set_result(words[0] == "approve")
                    else:
                        self.output({"command": "Unknown or expired approval"})
                elif line in ("pause", "cancel") and self.run_id:
                    try:
                        self.output(await getattr(self.client, line)(self.run_id))
                    except AgentPortError as error:
                        self.output({"error": error.code, "data": error.data})
                else:
                    self.output({"commands": "pause | cancel | approve NUMBER | deny NUMBER"})
        finally:
            self.input_closed = True
            for future in self.pending.values():
                if not future.done():
                    future.set_result(False)

    async def execute(self, args, lines, resume_checked=False):
        self.client.on_event(self.event).on_approval(self.approve)
        options = dict(max_tool_rounds=args.rounds, max_tool_calls=args.calls,
                       timeout_ms=args.timeout_ms)
        for key in ("model_timeout_ms", "max_stagnant_rounds", "max_tokens", "context_window_tokens", "auto_compact"):
            value = getattr(args, key, None)
            if value is not None:
                options[key] = value
        controls = asyncio.create_task(self.commands(lines))
        try:
            if args.action == "resume":
                if not resume_checked and not self.recovery(await self.client.get_run(args.run_id)):
                    return 2
                self.run_id = args.run_id
                answer = await self.client.resume(args.run_id, **options)
            else:
                if args.reasoning_effort is not None:
                    options["reasoning_effort"] = args.reasoning_effort
                if getattr(args, "team", None) is not None:
                    options["team"] = args.team
                answer = await self.client.run(args.prompt, model=args.model,
                                               persist=True, **options)
            self.output({"finalAnswer": answer, "runId": self.run_id})
            return 0
        except AgentPortError as error:
            self.output({"error": error.code, "data": error.data})
            return 2
        finally:
            controls.cancel()
            await asyncio.gather(controls, return_exceptions=True)


def member_grants(team):
    return [{"agent": member["name"], "tools": member.get("tools", [])}
            for stage in (team or {}).get("stages", []) for member in stage]


def authorize_grants(args, cli):
    """Authorize exactly the loaded plan, before configuring any server."""
    expected = {f"{entry['agent']}={tool}" for entry in member_grants(args.team)
                for tool in entry["tools"]}
    grants = args.grant
    if len(grants) != len(set(grants)) or set(grants) != expected:
        cli.error("Supply --grant MEMBER=TOOL exactly once for each tool in the reviewed team plan; extra or missing grants are refused.")


def load_team(path):
    try:
        with Path(path).open("rb") as file:
            data = file.read(1024 * 1024 + 1)
        if len(data) > 1024 * 1024:
            raise ValueError()
        plan = json.loads(data.decode("utf-8"))
        if not isinstance(plan, dict) or set(plan) - {"stages", "maxDepth", "maxRepeatedCalls"}:
            raise ValueError()
        stages = plan.get("stages")
        depth, repeated = plan.get("maxDepth", 8), plan.get("maxRepeatedCalls", 0)
        if (type(depth) is not int or not 1 <= depth <= 8 or
            type(repeated) is not int or not 0 <= repeated <= 512 or
            not isinstance(stages, list) or not 1 <= len(stages) <= depth):
            raise ValueError()
        names = set()
        budget_limits = {"maxModelCalls": 512, "maxToolCalls": 512, "maxToolRounds": 512,
                         "maxTokens": 1000000000, "maxContextBytes": 8388608, "maxToolResultBytes": 1048576}
        for stage in stages:
            if not isinstance(stage, list) or not 1 <= len(stage) <= 2:
                raise ValueError()
            for member in stage:
                if not isinstance(member, dict) or set(member) - {"name", "instructions", "model", "reasoningEffort", "tools", "budget"}:
                    raise ValueError()
                name, instructions = member.get("name"), member.get("instructions")
                if (not isinstance(name, str) or not re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]{0,63}", name) or name in names or
                    not isinstance(instructions, str) or not instructions.strip() or len(instructions.encode("utf-8")) > 32000):
                    raise ValueError()
                names.add(name)
                for key in ("model", "reasoningEffort"):
                    if key in member and (not isinstance(member[key], str) or not member[key].strip()):
                        raise ValueError()
                tools = member.get("tools", [])
                if (not isinstance(tools, list) or ("tools" in member and not 1 <= len(tools) <= 64)
                        or any(not valid_tool(tool) for tool in tools) or len(tools) != len(set(tools))):
                    raise ValueError()
                budget = member.get("budget", {})
                if (not isinstance(budget, dict) or set(budget) - budget_limits.keys() or
                    any(type(value) is not int or not 1 <= value <= budget_limits[key] for key, value in budget.items())):
                    raise ValueError()
        return plan
    except (OSError, ValueError, RecursionError):
        raise argparse.ArgumentTypeError("Use a trusted UTF-8 team JSON file up to 1 MiB with a nonempty stages array.") from None


def valid_tool(tool):
    if not isinstance(tool, str):
        return False
    server, separator, name = tool.partition(".")
    return bool(separator and re.fullmatch(r"[A-Za-z0-9_-]{1,32}", server) and
                re.fullmatch(r"[A-Za-z0-9_-]{1,64}" if server == "local" else r"[A-Za-z0-9_.-]{1,128}", name))


def parser():
    result = argparse.ArgumentParser(description=__doc__)
    result.add_argument("--profile", default="agent-demo", help="Reuse this profile for restart recovery")
    sub = result.add_subparsers(dest="action", required=True)
    for action in ("run", "resume"):
        command = sub.add_parser(action)
        config = command.add_mutually_exclusive_group(required=True)
        config.add_argument("--sample", action="store_true", help="Bundled synthetic read-only inventory")
        config.add_argument("--config", help="Reviewed, trusted MCP JSON config (executes its servers)")
        command.add_argument("--max-tokens", type=int, help="Local input + output threshold for this segment")
        command.add_argument("--context-window-tokens", type=int, help="Set a context window or lower the catalog window")
        command.add_argument("--auto-compact", action=argparse.BooleanOptionalAction, default=None,
                             help="Compact old history locally near the context limit")
        command.add_argument("--rounds", type=int, default=20, metavar="1..512")
        command.add_argument("--calls", type=int, default=64, metavar="1..512")
        command.add_argument("--timeout-ms", type=int, default=600000)
        command.add_argument("--model-timeout-ms", type=int, help="Limit each model request within this segment")
        command.add_argument("--max-stagnant-rounds", type=int, help="Pause before another unchanged batch (0 disables)")
        if action == "run":
            command.add_argument("--model", required=True)
            command.add_argument("--team", type=load_team, metavar="PLAN.json",
                                 help="Run reviewed stages before synthesis. Each member uses a model request.")
            command.add_argument("--grant", action="append", default=[], metavar="MEMBER=TOOL",
                                 help="Explicitly authorize each exact tool grant in --team; repeat per grant")
            command.add_argument("--reasoning-effort", help="Exact level from connect. Omit for provider default.")
            command.add_argument("--prompt", default=PROMPT)
        else:
            command.add_argument("run_id")
    sub.add_parser("connect", help="Sign in explicitly and list visible model slugs")
    sub.add_parser("sign-out", help="Disconnect the selected demo profile")
    sub.add_parser("list")
    for action in ("get", "cancel", "delete"):
        sub.add_parser(action).add_argument("run_id")
    return result


async def main(argv=None, client_factory=AgentPort, lines_factory=console_lines):
    cli = parser()
    args = cli.parse_args(argv)
    if args.action == "run":
        authorize_grants(args, cli)
    if args.action == "run" and args.team is not None and args.reasoning_effort == "ultra":
        cli.error("--team cannot be combined with --reasoning-effort ultra")
    if args.action in ("run", "resume"):
        for key, low, high in (("rounds", 1, 512), ("calls", 1, 512), ("timeout_ms", 1, 86400000),
                               ("model_timeout_ms", 1, 86400000), ("max_stagnant_rounds", 0, 512),
                               ("max_tokens", 1, 1000000000), ("context_window_tokens", 256, 100000000)):
            value = getattr(args, key)
            if value is not None and not low <= value <= high:
                cli.error(f"--{key.replace('_', '-')} must be between {low} and {high}")
    async with client_factory(APP, profile=args.profile) as client:
        try:
            if args.action in ("connect", "run", "resume") and lines_factory is console_lines and not (
                    sys.stdin.isatty() and sys.stdout.isatty()):
                show({"stopped": "Use an interactive terminal for sign-in, model requests and approvals."})
                return 2
            if args.action == "connect":
                state = await client.get_session()
                if state["state"] != "connected":
                    if input("Open browser to authorize Agent run demo? Type connect: ") != "connect":
                        return 2
                    state = await client.sign_in()
                if state["state"] != "connected":
                    show({"session": state["state"]})
                    return 2
                show({"models": [{k: m[k] for k in ("slug", "reasoningEfforts", "defaultReasoningEffort", "contextWindowTokens") if k in m}
                                 for m in await client.list_models()]})
                return 0
            if args.action == "sign-out":
                result = await client.sign_out()
                show({k: result[k] for k in ("state", "warning") if k in result})
                return 0
            if args.action == "list":
                show(await client.list_runs())
                return 0
            if args.action in ("get", "cancel", "delete"):
                method = {"get": "get_run", "delete": "delete_run"}.get(args.action, args.action)
                show(await getattr(client, method)(args.run_id))
                return 0
            session = await client.get_session()
            if session.get("state") != "connected":
                show({"session": session.get("state"), "stopped": "Sign in separately before sending a model request."})
                return 2
            show({"notice": "Explicit run/resume sends context to your selected provider and consumes plan allowance or credits. Checkpoints may contain sensitive task data.",
                  "commands": "pause | cancel | approve NUMBER | deny NUMBER"})
            if args.action == "run" and args.team is not None:
                grants = member_grants(args.team)
                summary = {
                    "notice": "Each member receives the original task and earlier stages' outputs. "
                              "Model attempts and actual tool calls each spend one shared call. "
                              "Member grants require approval for every call.",
                    "stages": len(args.team["stages"]), "memberGrants": grants,
                    "maxDepth": args.team.get("maxDepth", 8),
                }
                if "maxRepeatedCalls" in args.team or any(entry["tools"] for entry in grants):
                    summary["maxRepeatedCalls"] = args.team.get("maxRepeatedCalls", 0)
                show(summary)
            if args.action == "run" and args.config and args.prompt == PROMPT:
                cli.error("Supply --prompt with your own trusted --config")
            view = Demo(client, args.sample)
            if args.action == "resume" and not view.recovery(await client.get_run(args.run_id)):
                return 2
            if args.sample:
                await client.configure({"memory": False, "mcpServers": {"inventory": {
                    "command": sys.executable,
                    "args": ["-I", str(Path(__file__).with_name("mcp_inventory.py").resolve())]}},
                    "permissions": {"inventory.stock": "ask"}})
            else:
                await client.configure_file(str(Path(args.config).resolve()))
            if any(tool.get("permission") == "allow" for tool in await client.list_tools()):
                show({"stopped": "This demo requires ask or deny permissions; remove allow rules from the trusted configuration."})
                return 2
            return await view.execute(args, lines_factory(), resume_checked=args.action == "resume")
        except AgentPortError as error:
            show({"error": error.code, "data": error.data})
            return 2


if __name__ == "__main__":
    try:
        raise SystemExit(asyncio.run(main()))
    except KeyboardInterrupt:
        print("Interrupted. Inspect persisted state with list/get before any resume.")
        raise SystemExit(130)
