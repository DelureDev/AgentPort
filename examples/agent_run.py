"""Interactive agent tech demo. Requires a locally installed prerelease SDK/core."""
import argparse
import asyncio
import json
from pathlib import Path
import sys
import threading

from agentport import AgentPort, AgentPortError

APP = "Agent run demo"
PROMPT = ("Check synthetic pencil and pen stock using inventory.stock. Compare the "
          "quantities, check the lower-stock item again, and report a concise final answer.")


def show(value):
    # Escape terminal control characters from external descriptions/results.
    print(json.dumps(value, ensure_ascii=True), flush=True)


async def console_lines():
    """A daemon input reader never holds up shutdown when a run finishes."""
    loop = asyncio.get_running_loop()
    queue = asyncio.Queue()

    def read():
        for line in sys.stdin:
            try:
                loop.call_soon_threadsafe(queue.put_nowait, line.strip())
            except RuntimeError:
                return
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
    def __init__(self, client, sample=False, output=show):
        self.client, self.sample, self.output = client, sample, output
        self.run_id = None
        self.pending = {}
        self.next_approval = 0
        self.input_closed = False

    def event(self, event):
        self.run_id = event.get("runId", self.run_id)
        # Render only observed progress, never model reasoning or tool payloads.
        self.output({k: event[k] for k in (
            "runId", "seq", "type", "round", "callId", "server", "name",
            "description", "timestampMs", "durationMs", "status", "budget", "error"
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
        self.output({"approval": token, "request": request,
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

    async def execute(self, args, lines):
        self.client.on_event(self.event).on_approval(self.approve)
        options = dict(max_tool_rounds=args.rounds, max_tool_calls=args.calls,
                       timeout_ms=args.timeout_ms)
        controls = asyncio.create_task(self.commands(lines))
        try:
            if args.action == "resume":
                state = await self.client.get_run(args.run_id)
                self.output(state)
                if (not state.get("resumable") or
                    state.get("recovery") == "verify_operation" or
                    any(c.get("state") in ("unknown", "sent") for c in state.get("calls", []))):
                    self.output({"refused": "Recovery requires external verification; no automatic retry.",
                                 "runId": args.run_id})
                    return 2
                self.run_id = args.run_id
                answer = await self.client.resume(args.run_id, **options)
            else:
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


def parser():
    result = argparse.ArgumentParser(description=__doc__)
    result.add_argument("--profile", default="agent-demo", help="Reuse this profile for restart recovery")
    sub = result.add_subparsers(dest="action", required=True)
    for action in ("run", "resume"):
        command = sub.add_parser(action)
        config = command.add_mutually_exclusive_group(required=True)
        config.add_argument("--sample", action="store_true", help="Bundled synthetic read-only inventory")
        config.add_argument("--config", help="Reviewed, trusted MCP JSON config (executes its servers)")
        command.add_argument("--rounds", type=int, default=20, choices=range(1, 21))
        command.add_argument("--calls", type=int, default=64, choices=range(1, 65))
        command.add_argument("--timeout-ms", type=int, default=600000)
        if action == "run":
            command.add_argument("--model", required=True)
            command.add_argument("--prompt", default=PROMPT)
        else:
            command.add_argument("run_id")
    sub.add_parser("list")
    for action in ("get", "pause", "cancel", "delete"):
        sub.add_parser(action).add_argument("run_id")
    return result


async def main(argv=None, client_factory=AgentPort, lines_factory=console_lines):
    cli = parser()
    args = cli.parse_args(argv)
    if args.action in ("run", "resume") and not 1 <= args.timeout_ms <= 600000:
        cli.error("--timeout-ms must be between 1 and 600000")
    async with client_factory(APP, profile=args.profile) as client:
        try:
            if args.action == "list":
                show(await client.list_runs())
                return 0
            if args.action in ("get", "pause", "cancel", "delete"):
                method = {"get": "get_run", "delete": "delete_run"}.get(args.action, args.action)
                show(await getattr(client, method)(args.run_id))
                return 0
            session = await client.get_session()
            if session.get("state") != "connected":
                show({"session": session.get("state"), "stopped": "Sign in separately before sending a model request."})
                return 2
            show({"notice": "Explicit run/resume sends context to your selected provider and consumes plan allowance or credits. Checkpoints may contain sensitive task data.",
                  "commands": "pause | cancel | approve NUMBER | deny NUMBER"})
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
            return await Demo(client, args.sample).execute(args, lines_factory())
        except AgentPortError as error:
            show({"error": error.code, "data": error.data})
            return 2


if __name__ == "__main__":
    try:
        raise SystemExit(asyncio.run(main()))
    except KeyboardInterrupt:
        print("Interrupted. Inspect persisted state with list/get before any resume.")
        raise SystemExit(130)
