"""Verify installed release SDKs without sign-in. Requires Python 3.11+, Node 22+,
.NET SDK 8, and `npm --prefix sdks/typescript ci --ignore-scripts` beforehand.

Usage: python sdks/verify_install.py PATH_TO_DIR_OF_PACKAGES
All consumers, package caches and working directories are external temporary files.
Only randomly named new profiles are used; no existing profile is inspected.
"""

import argparse
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import sysconfig
import tempfile
import uuid
from xml.sax.saxutils import escape

REPO = Path(__file__).resolve().parents[1]


def host_target(system=None, machine=None):
    # Windows WMI machine queries can fail transiently. Use the interpreter's
    # build platform for a native Windows process; explicit inputs remain testable.
    if system is None and machine is None and os.name == "nt":
        if sysconfig.get_platform() == "win-amd64":
            return "win_amd64"
        raise ValueError("unsupported verification host")
    system = system or platform.system()
    machine = (machine or platform.machine()).lower()
    arch = {"amd64": "x64", "x86_64": "x64", "arm64": "arm64", "aarch64": "arm64"}.get(machine)
    targets = {
        ("Windows", "x64"): "win_amd64",
        ("Darwin", "arm64"): "macosx_11_0_arm64",
        ("Linux", "x64"): "manylinux_2_35_x86_64",
        ("Linux", "arm64"): "manylinux_2_35_aarch64",
    }
    if (system, arch) not in targets:
        raise ValueError("unsupported verification host")
    return targets[system, arch]


def host_rid(system=None, machine=None):
    return {"win_amd64": "win-x64", "macosx_11_0_arm64": "osx-arm64",
            "manylinux_2_35_x86_64": "linux-x64", "manylinux_2_35_aarch64": "linux-arm64"}[host_target(system, machine)]


def select_artifacts(packages, system=None, machine=None):
    rid = host_rid(system, machine)
    from package_release import wheel, npm_archive, nuget_archive
    return tuple(single(packages, name(rid)) for name in (wheel, npm_archive, nuget_archive))


def single(directory, pattern):
    matches = list(directory.glob(pattern))
    if len(matches) != 1:
        raise ValueError(f"expected exactly one {pattern} artifact")
    return matches[0].resolve()


def run(command, cwd, env, timeout=180):
    subprocess.run([str(arg) for arg in command], cwd=cwd, env=env, check=True, timeout=timeout)


def write(path, content):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


def profile():
    return "sdk-verify-" + uuid.uuid4().hex


def dotnet_environment(root):
    # A fresh CLI home triggers .NET first-use setup. On Windows the SDK can
    # append its temporary tools directory to the user's persistent PATH.
    home = root / "dotnet-home"
    home.mkdir(parents=True, exist_ok=True)
    return {
        "DOTNET_CLI_HOME": str(home),
        "DOTNET_ADD_GLOBAL_TOOLS_TO_PATH": "0",
        "DOTNET_GENERATE_ASPNET_CERTIFICATE": "0",
        "DOTNET_CLI_TELEMETRY_OPTOUT": "1",
        "DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE": "1",
        "DOTNET_NOLOGO": "1",
        # A compiler server can retain loaded analyzers under the temporary
        # directory after dotnet exits, preventing Windows from removing it.
        "UseSharedCompilation": "false",
    }


def check_node(parser, node, interop):
    minimum = 24 if interop else 22
    if int(subprocess.check_output([node, "--version"], text=True).strip().lstrip("v").split(".")[0]) < minimum:
        parser.error(f"Node {minimum}+ is required" + (" for --mcp-interop" if interop else ""))


def main():
    if sys.version_info < (3, 11):
        raise SystemExit("Python 3.11+ is required")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("packages", type=Path)
    parser.add_argument("--local", action="store_true", help="verify a complete three-SDK build for this host")
    parser.add_argument("--agent", action="store_true", help="also verify agent protocol, events and lifecycle with no model requests")
    parser.add_argument("--mcp-interop", action="store_true",
                        help="Node 24+ only. Install pinned QA servers from npm and exercise stdio and loopback HTTP")
    parser.add_argument("--runtime-stress", action="store_true", help="100 late approvals per SDK plus four-Core image and resource checks (1000 inputs)")
    args = parser.parse_args()
    packages = args.packages.resolve(strict=True)
    from package_release import verify, verify_local
    from mcp_smoke import run_smoke, run_reconnect
    from example_smoke import run_examples, run_catalog
    if args.local:
        verify_local(packages, host_rid())
    else:
        verify(packages)
    wheel, tgz, nupkg = select_artifacts(packages)
    rid = host_rid()
    npm = shutil.which("npm.cmd" if os.name == "nt" else "npm")
    node, dotnet = shutil.which("node"), shutil.which("dotnet")
    if not all((npm, node, dotnet)):
        parser.error("npm, Node 22+ and .NET SDK 8 must be installed")
    check_node(parser, node, args.mcp_interop)
    compiler = REPO / "sdks/typescript/node_modules/typescript/bin/tsc"
    if not compiler.is_file():
        parser.error("run npm --prefix sdks/typescript ci --ignore-scripts first")
    with tempfile.TemporaryDirectory(prefix="agentport-installed-") as temporary:
        root = Path(temporary).resolve()
        if root == REPO or REPO in root.parents:
            parser.error("temporary directory must be outside the repository; set TMPDIR/TEMP")
        env = {key: value for key, value in os.environ.items()
               if not key.upper().startswith(("PIP_", "NPM_CONFIG_"))
               and key.upper() not in {"PYTHONPATH", "PYTHONHOME", "NODE_OPTIONS", "USESHAREDCOMPILATION"}}
        env.update({"npm_config_cache": str(root / "npm-cache"),
                    "npm_config_userconfig": str(root / "npmrc"),
                    "npm_config_globalconfig": str(root / "npmrc-global"),
                    "NUGET_PACKAGES": str(root / "nuget-packages"),
                    "NUGET_HTTP_CACHE_PATH": str(root / "nuget-http-cache"),
                    "NUGET_SCRATCH": str(root / "nuget-scratch"),
                    "PYTHONNOUSERSITE": "1", "PIP_CONFIG_FILE": os.devnull})
        env.update(dotnet_environment(root))
        # Prevent any SDK/core from resolving the user's real profile directories.
        for name, relative in {
            "HOME": "home", "USERPROFILE": "home", "APPDATA": "home/AppData/Roaming",
            "LOCALAPPDATA": "home/AppData/Local", "XDG_CONFIG_HOME": "home/.config",
            "XDG_DATA_HOME": "home/.local/share", "XDG_CACHE_HOME": "home/.cache",
        }.items():
            directory = root / relative
            directory.mkdir(parents=True, exist_ok=True)
            env[name] = str(directory)
        versions = subprocess.check_output([dotnet, "--list-sdks"], cwd=root, env=env, text=True)
        sdks = re.findall(r"^(8\.0\.\d+) \[", versions, re.MULTILINE)
        if not sdks:
            parser.error(".NET SDK 8 is required; this verifier never downloads an SDK")
        sdk = max(sdks, key=lambda version: tuple(map(int, version.split("."))))
        # venv uses the bundled ensurepip, then installs only our local wheel.
        run([sys.executable, "-m", "venv", root / "python"], root, env)
        python = root / "python" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
        run([python, "-m", "pip", "install", "--no-index", "--no-deps", "--disable-pip-version-check", wheel], root, env)
        # Exercise the actual SDK encoders and real Core decoders without a
        # model request. The signed-out profile must reject *after* validation.
        import base64
        png = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAAXNSR0IArs4c6QAAAARnQU1BAACxjwv8YQUAAAAJcEhZcwAADsMAAA7DAcdvqGQAAAAMSURBVBhXY2CgHAAAAEQAAX05j8EAAAAASUVORK5CYII="
        jpg = base64.b64encode((REPO / "core/src/engine/tests/synthetic.jpg").read_bytes()).decode()
        write(root / "python-check.py", f'''
import asyncio
from agentport import AgentPort, AgentPortError
async def main():
    async with AgentPort("SDK installed verification", profile={profile()!r}) as client:
        assert (await client.get_session())["state"] == "signed-out", "expected signed-out"
        try:
            await client.list_models()
        except AgentPortError as error:
            assert error.code == "reauth_required", "unexpected model error"
        else:
            raise AssertionError("models should require authentication")
        await client.clear()
        if {args.agent!r}:
            import base64
            for operation, expected in [
                (lambda: client.inspect_image(base64.b64decode("{png}"), "test"), "reauth_required"),
                (lambda: client.inspect_image(base64.b64decode("{jpg}"), "test"), "reauth_required"),
                (lambda: client.inspect_image(bytes([255,216,255]), "test"), "invalid_image"),
                (lambda: client.search_web("test"), "reauth_required"),
                (lambda: client.create_agent_session("test"), "reauth_required"),
            ]:
                try:
                    await operation()
                except AgentPortError as error:
                    assert error.code == expected, error.code
                else:
                    raise AssertionError("signed-out extension accepted")
            assert (await client.get_session())["state"] == "signed-out"
            try:
                await client.chat("test", model="offline", reasoning_effort="auto")
            except AgentPortError as error:
                assert error.code == "unsupported_reasoning_effort"
            else:
                raise AssertionError("reserved effort accepted")
            try:
                await client.run("test", team={{"stages": []}})
            except AgentPortError as error:
                assert error.code == "invalid_params", "team validation must precede login"
            else:
                raise AssertionError("empty team accepted")
            try:
                await client.run("test", team={{"maxDepth": 0, "stages": [[{{"name": "analyst", "instructions": "Analyze"}}]]}})
            except AgentPortError as error:
                assert error.code == "invalid_params", "team controls validation must precede login"
            else:
                raise AssertionError("invalid team depth accepted")
            try:
                await client.run("test", team={{"maxDepth": 1, "maxRepeatedCalls": 0, "stages": [[{{"name": "analyst", "instructions": "Analyze", "tools": ["local.unregistered"], "budget": {{"maxModelCalls": 1, "maxToolCalls": 1, "maxToolRounds": 1, "maxTokens": 1, "maxContextBytes": 1, "maxToolResultBytes": 1}}}}]]}})
            except AgentPortError as error:
                assert error.code == "permission_denied", "unavailable grants must be rejected before login"
            else:
                raise AssertionError("unavailable member grant accepted")
            assert await client.get_usage() is None
            try:
                await client.list_chats()
            except AgentPortError as error:
                assert error.code == "chat_storage_unavailable"
            else:
                raise AssertionError("chat storage must require authenticated owner")
            events = []
            client.on_event(events.append)
            try:
                await client.run("test", model="offline", max_tool_rounds=512, max_tool_calls=512, max_context_bytes=1, timeout_ms=86400000, model_timeout_ms=900000, max_stagnant_rounds=3, max_tokens=5000, context_window_tokens=2048, team={{"stages": [[{{"name": "analyst", "instructions": "Analyze the task", "model": "offline-child", "reasoningEffort": "high"}}], [{{"name": "reviewer", "instructions": "Review earlier outputs"}}]]}})
            except AgentPortError as error:
                assert error.data["reason"] == "context_limit" and error.data["resumable"]
                rid = error.data["runId"]
            else:
                raise AssertionError("context limit bypassed")
            assert [e["type"] for e in events] == ["run.started", "run.paused"]
            assert (await client.get_usage())["maxTokens"] == 5000
            info = await client.get_run(rid)
            assert info["status"] == "paused"
            assert info["team"]["stages"][0][0]["name"] == "analyst"
            assert info["team"]["stages"][0][0]["model"] == "offline-child"
            assert info["team"]["stages"][0][0]["state"] == "planned"
            assert "instructions" not in info["team"]["stages"][0][0]
            assert (await client.cancel(rid))["status"] == "cancelled"
            await client.delete_run(rid)
            assert not await client.list_runs()
asyncio.run(main())
print("PASS installed Python SDK")
''')
        run([python, "-I", root / "python-check.py"], root, env)
        js = root / "javascript"
        write(js / "package.json", json.dumps({"private": True, "type": "module"}))
        run([npm, "install", "--ignore-scripts", "--offline", "--no-audit", "--no-fund", "--no-package-lock", tgz], js, env)
        node_agent = '''
    for (const encoded of ["__PNG__", "__JPEG__"]) {
      const image = Uint8Array.from(atob(encoded), c => c.charCodeAt(0));
      try { await client.inspectImage({image, text:"test"}); throw Error("unauthorized inspection"); }
      catch (e) { if (!(e instanceof AgentPortError) || e.code !== "reauth_required") throw e; }
    }
    try { await client.inspectImage({image:new Uint8Array([255,216,255]),text:"test"}); throw Error("bad image accepted"); }
    catch (e) { if (!(e instanceof AgentPortError) || e.code !== "invalid_image") throw e; }
    try { await client.searchWeb("test"); throw Error("unauthorized search"); }
    catch (e) { if (!(e instanceof AgentPortError) || e.code !== "reauth_required") throw e; }
    try { await client.createAgentSession("test"); throw Error("unsigned session"); }
    catch (e) { if (!(e instanceof AgentPortError) || e.code !== "reauth_required") throw e; }
    try { await client.chat("test", { model: "offline", reasoningEffort: "auto" }); throw Error("reserved effort accepted"); }
    catch (e) { if (!(e instanceof AgentPortError) || e.code !== "unsupported_reasoning_effort") throw e; }
    try { await client.run("test", {team: {stages: []}}); throw Error("empty team accepted"); }
    catch (e) { if (!(e instanceof AgentPortError) || e.code !== "invalid_params") throw e; }
    try { await client.run("test", {team: {maxDepth: 0, stages: [[{name: "analyst", instructions: "Analyze"}]]}}); throw Error("invalid team depth accepted"); }
    catch (e) { if (!(e instanceof AgentPortError) || e.code !== "invalid_params") throw e; }
    try { await client.run("test", {team: {maxDepth: 1, maxRepeatedCalls: 0, stages: [[{name: "analyst", instructions: "Analyze", tools: ["local.unregistered"], budget: {maxModelCalls: 1, maxToolCalls: 1, maxToolRounds: 1, maxTokens: 1, maxContextBytes: 1, maxToolResultBytes: 1}}]]}}); throw Error("unavailable member grant accepted"); }
    catch (e) { if (!(e instanceof AgentPortError) || e.code !== "permission_denied") throw e; }
    if (await client.getUsage() !== null) throw Error("expected no prior usage");
    try { await client.listChats(); throw Error("unsigned chat storage"); }
    catch (e) { if (!(e instanceof AgentPortError) || e.code !== "chat_storage_unavailable") throw e; }
    let types = "";
    client.onEvent(e => { types += e.type + ","; });
    let rid = "";
    try { await client.run("test", { model: "offline", maxToolRounds: 512, maxToolCalls: 512, maxContextBytes: 1, timeoutMs: 86400000, modelTimeoutMs: 900000, maxStagnantRounds: 3, maxTokens: 5000, contextWindowTokens: 2048, team: {stages: [[{name: "analyst", instructions: "Analyze the task", model: "offline-child", reasoningEffort: "high"}], [{name: "reviewer", instructions: "Review earlier outputs"}]]} }); }
    catch (e) {
      if (!(e instanceof AgentPortError) || e.data.reason !== "context_limit" || !e.data.resumable) throw e;
      rid = String(e.data.runId);
    }
    if (!rid || types !== "run.started,run.paused," || (await client.getRun(rid)).status !== "paused") throw Error("agent events");
    const teamInfo = JSON.stringify((await client.getRun(rid)).team);
    if (!teamInfo || !teamInfo.includes('"name":"analyst"') || !teamInfo.includes('"model":"offline-child"') || !teamInfo.includes('"state":"planned"') || teamInfo.includes('Analyze the task')) throw Error("team inspection");
    if ((await client.getUsage())?.maxTokens !== 5000) throw Error("token options");
    await client.cancel(rid);
    await client.deleteRun(rid);
    if ((await client.listRuns()).length !== 0) throw Error("agent lifecycle");
''' if args.agent else ''
        node_agent = node_agent.replace("__PNG__", png).replace("__JPEG__", jpg)
        def js_check(selected_profile):
            return f'''
import {{ AgentPort, AgentPortError }} from '@agentport/connector';
const client = new AgentPort('SDK installed verification', {{ profile: {json.dumps(selected_profile)} }});
try {{
  if ((await client.getSession()).state !== 'signed-out') throw new Error('expected signed-out');
  let rejected = false;
  try {{ await client.listModels(); }} catch (error) {{
    if (!(error instanceof AgentPortError) || error.code !== 'reauth_required') throw new Error('unexpected model error');
    rejected = true;
  }}
  if (!rejected) throw new Error('models should require authentication');
  await client.clear();
{node_agent}
}} finally {{ await client.close(); }}
console.log('PASS installed JavaScript/TypeScript SDK');
'''
        write(js / "check.mjs", js_check(profile()))
        run([node, js / "check.mjs"], js, env)
        # Compile and execute a standalone consumer of installed declarations.
        write(js / "check.mts", js_check(profile()))
        run([node, compiler, "--strict", "--target", "ES2022", "--module", "NodeNext",
             "--moduleResolution", "NodeNext", "--outDir", js / "compiled", js / "check.mts"], js, env)
        run([node, js / "compiled/check.mjs"], js, env)
        cs = root / "csharp"
        write(cs / "global.json", json.dumps({"sdk": {"version": sdk, "rollForward": "disable"}}))
        source = root / "nuget-source"
        source.mkdir()
        shutil.copy2(nupkg, source / nupkg.name)
        write(cs / "NuGet.Config", f'''<configuration><packageSources><clear/><add key="local" value="{escape(str(source), {'"': '&quot;'})}" /></packageSources></configuration>''')
        from package_release import VER
        write(cs / "Consumer.csproj", f'''<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup>
<OutputType>Exe</OutputType><TargetFramework>net8.0</TargetFramework>
<ImplicitUsings>enable</ImplicitUsings><Nullable>enable</Nullable><NuGetAudit>false</NuGetAudit>
</PropertyGroup><ItemGroup><PackageReference Include="AgentPort.{rid}" Version="[{VER}]" /></ItemGroup></Project>''')
        cs_agent = '''
    foreach (var encoded in new[] {"__PNG__", "__JPEG__"}) {
        try { await client.InspectImageAsync(Convert.FromBase64String(encoded), "test"); throw new Exception("unauthorized inspection"); }
        catch (AgentPortException e) when (e.Code == "reauth_required") {}
    }
    try { await client.InspectImageAsync(new byte[]{255,216,255}, "test"); throw new Exception("bad image accepted"); }
    catch (AgentPortException e) when (e.Code == "invalid_image") {}
    try { await client.SearchWebAsync("test"); throw new Exception("unauthorized search"); }
    catch (AgentPortException e) when (e.Code == "reauth_required") {}
    try { await client.CreateAgentSessionAsync("test"); throw new Exception("unsigned session"); }
    catch (AgentPortException e) when (e.Code == "reauth_required") {}
    try { await client.ChatAsync("test", model: "offline", reasoningEffort: "auto"); throw new Exception("reserved effort accepted"); }
    catch (AgentPortException e) when (e.Code == "unsupported_reasoning_effort") { }
    try { await client.RunAsync("test", team: new AgentTeam(Array.Empty<TeamAgent[]>())); throw new Exception("empty team accepted"); }
    catch (AgentPortException e) when (e.Code == "invalid_params") { }
    try { await client.RunAsync("test", team: new AgentTeam(new[] { new[] { new TeamAgent("analyst", "Analyze") } }) { MaxDepth = 0 }); throw new Exception("invalid team depth accepted"); }
    catch (AgentPortException e) when (e.Code == "invalid_params") { }
    try { await client.RunAsync("test", team: new AgentTeam(new[] { new[] { new TeamAgent("analyst", "Analyze") { Tools = new[] { "local.unregistered" }, Budget = new TeamBudget { MaxModelCalls = 1, MaxToolCalls = 1, MaxToolRounds = 1, MaxTokens = 1, MaxContextBytes = 1, MaxToolResultBytes = 1 } } } }) { MaxDepth = 1, MaxRepeatedCalls = 0 }); throw new Exception("unavailable member grant accepted"); }
    catch (AgentPortException e) when (e.Code == "permission_denied") { }
    if (await client.GetUsageAsync() != null) throw new Exception("expected no prior usage");
    try { await client.ListChatsAsync(); throw new Exception("unsigned chat storage"); }
    catch (AgentPortException e) when (e.Code == "chat_storage_unavailable") { }
    string types = "", rid = "";
    client.OnEvent += e => types += e["type"]!.GetValue<string>() + ",";
    try { await client.RunAsync("test", model: "offline", maxToolRounds: 512, maxToolCalls: 512, maxContextBytes: 1, timeoutMs: 86400000, modelTimeoutMs: 900000, maxStagnantRounds: 3, maxTokens: 5000, contextWindowTokens: 2048, team: new AgentTeam(new TeamAgent[][] { new[] { new TeamAgent("analyst", "Analyze the task", "offline-child", "high") }, new[] { new TeamAgent("reviewer", "Review earlier outputs") } })); }
    catch (AgentPortException e) {
        if (e.ErrorData?["reason"]?.GetValue<string>() != "context_limit" || e.ErrorData?["resumable"]?.GetValue<bool>() != true) throw;
        rid = e.ErrorData!["runId"]!.GetValue<string>();
    }
    if (rid == "" || types != "run.started,run.paused," || (await client.GetRunAsync(rid))?["status"]?.GetValue<string>() != "paused") throw new Exception("agent events");
    var member = (await client.GetRunAsync(rid))?["team"]?["stages"]?[0]?[0];
    if (member?["name"]?.GetValue<string>() != "analyst" || member?["model"]?.GetValue<string>() != "offline-child" || member?["state"]?.GetValue<string>() != "planned" || member?["instructions"] != null) throw new Exception("team inspection");
    if ((await client.GetUsageAsync())?["maxTokens"]?.GetValue<int>() != 5000) throw new Exception("token options");
    await client.CancelAsync(rid);
    await client.DeleteRunAsync(rid);
    if ((await client.ListRunsAsync())?.AsArray().Count != 0) throw new Exception("agent lifecycle");
''' if args.agent else ''
        cs_agent = cs_agent.replace("__PNG__", png).replace("__JPEG__", jpg)
        write(cs / "Program.cs", f'''
using AgentPort;
await using var client = new AgentPortClient("SDK installed verification", {json.dumps(profile())});
if ((await client.GetSessionAsync())?["state"]?.GetValue<string>() != "signed-out") throw new Exception("expected signed-out");
var rejected = false;
try {{ await client.ListModelsAsync(); }} catch (AgentPortException error) {{
    if (error.Code != "reauth_required") throw new Exception("unexpected model error");
    rejected = true;
}}
if (!rejected) throw new Exception("models should require authentication");
await client.ClearAsync();
{cs_agent}
Console.WriteLine("PASS installed C# SDK");
''')
        run([dotnet, "restore", cs / "Consumer.csproj", "--configfile", cs / "NuGet.Config", "--packages", root / "nuget-packages"], cs, env)
        run([dotnet, "run", "--no-restore", "--project", cs / "Consumer.csproj"], cs, env)
        if args.mcp_interop:
            qa = root / "mcp-interop"
            qa.mkdir()
            for filename in ("package.json", "package-lock.json", "probe.py", "http.mjs"):
                shutil.copyfile(REPO / "scripts/mcp-interop" / filename, qa / filename)
            clean = {k: v for k, v in env.items() if k.upper() in {
                "PATH", "PATHEXT", "SYSTEMROOT", "WINDIR", "SYSTEMDRIVE", "COMSPEC",
                "TMP", "TEMP", "TMPDIR", "HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA",
                "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME",
                "NPM_CONFIG_CACHE", "NPM_CONFIG_USERCONFIG", "NPM_CONFIG_GLOBALCONFIG",
            }}
            run([npm, "ci", "--ignore-scripts", "--no-audit", "--no-fund"], qa, clean)
            run([python, "-I", qa / "probe.py", node], qa, clean)
        run_smoke(root, env, python, node, dotnet, js, cs, stress=args.runtime_stress)
        run_examples(root, env, python, node, dotnet, js, cs)
        if args.agent:
            run_reconnect(root, env, python)
            run_catalog(root, env, python, node, dotnet, js, cs)
            run([python, "-I", "-m", "unittest", "discover", "-s", REPO / "examples/tests", "-v"], root, env)
        if args.runtime_stress:
            shutil.copyfile(REPO / "sdks/runtime_stress.py", root / "runtime_stress.py")
            clean = {key: value for key, value in env.items() if key.upper() in {
                "PATH", "PATHEXT", "SYSTEMROOT", "WINDIR", "COMSPEC", "SYSTEMDRIVE",
                "HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "XDG_CONFIG_HOME",
                "XDG_DATA_HOME", "XDG_CACHE_HOME", "TMP", "TEMP", "TMPDIR",
            }}
            run([python, "-I", root / "runtime_stress.py"], root, clean, timeout=165)
    print("PASS all installed release SDKs; no sign-in performed")


if __name__ == "__main__":
    main()
