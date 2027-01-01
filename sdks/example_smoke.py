"""Exercise the shipped inventory examples against verifier-installed artifacts."""
import json
from pathlib import Path
import shutil
import subprocess
import sys

REPO = Path(__file__).resolve().parents[1]


def run_examples(root, env, python, node, dotnet, js, cs):
    root, js, cs = Path(root), Path(js), Path(cs)
    examples = root / "inventory-examples"
    shutil.copytree(REPO / "examples", examples, ignore=shutil.ignore_patterns(
        "bin", "obj", "__pycache__", "agentport-session-state.json", "agent-sessions"))
    config = examples / "inventory.json"
    config.write_text(json.dumps({"memory": False, "mcpServers": {"inventory": {
        "command": str(Path(sys.executable).resolve()),
        "args": ["-I", str(examples / "mcp_inventory.py")]}}}), encoding="utf-8")

    def run(command, cwd):
        subprocess.run([str(x) for x in command], cwd=cwd, env=env, check=True, timeout=180)

    run([python, "-I", examples / "inventory.py", config], root)
    for suffix in ("mjs", "mts"):
        shutil.copy2(examples / ("inventory." + suffix), js / ("inventory." + suffix))
    run([node, js / "inventory.mjs", config], js)
    compiler = REPO / "sdks/typescript/node_modules/typescript/bin/tsc"
    run([node, compiler, "--strict", "--target", "ES2022", "--module", "NodeNext",
         "--moduleResolution", "NodeNext", "--outDir", js / "inventory-compiled", js / "inventory.mts"], js)
    run([node, js / "inventory-compiled/inventory.mjs", config], js)
    program = cs / "Program.cs"
    previous = program.read_bytes()
    try:
        shutil.copyfile(examples / "Inventory.cs", program)
        run([dotnet, "run", "--no-restore", "--project", cs / "Consumer.csproj", "--", config], cs)
    finally:
        program.write_bytes(previous)
    print("PASS installed Python, JavaScript, TypeScript and C# inventory examples")


def run_catalog(root, env, python, node, dotnet, js, cs):
    """Run the actual samples outside the checkout. Never give live mode a TTY."""
    examples = REPO / "examples/agent-sessions"
    project = cs / "catalog"
    project.mkdir()
    for target in (root / "catalog.py", js / "catalog.mjs", project / "Program.cs", project / "Catalog.csproj"):
        shutil.copyfile(examples / target.name, target)
    subprocess.run([dotnet, "restore", "Catalog.csproj", "--configfile", str(cs / "NuGet.Config"),
                    "--source", str(root / "nuget-source"), "--packages", str(root / "nuget-packages")],
                   cwd=project, env=env, check=True, timeout=180)
    for cwd, command in (
        (root, [python, "-I", "catalog.py"]),
        (js, [node, "catalog.mjs"]),
        (project, [dotnet, "run", "--no-restore", "--project", "Catalog.csproj", "--"]),
    ):
        for args, expected in (
            ([], "Synthetic catalog: 17 pencils."),
            (["--live", "--profile", "synthetic", "--model", "fixture", "--image", "absent.png"],
             "Declined. No SDK requests made."),
        ):
            result = subprocess.run(command + args, cwd=cwd, env=env, input=b"LIVE\n",
                                    stdout=subprocess.PIPE, check=True, timeout=180)
            if expected.encode() not in result.stdout or (cwd / "agentport-session-state.json").exists():
                raise RuntimeError("Unexpected catalog output or state file")
    # Compile the actual strict app host against the installed package declarations.
    host = js / "catalog-host.mts"
    shutil.copyfile(examples / host.name, host)
    demo = js / "catalog-host-demo.mts"
    shutil.copyfile(examples / demo.name, demo)
    compiler = REPO / "sdks/typescript/node_modules/typescript/bin/tsc"
    subprocess.run([node, str(compiler), "--strict", "--target", "ES2022", "--module", "NodeNext",
                    "--moduleResolution", "NodeNext", "--outDir", str(js / "catalog-compiled"), str(demo)],
                   cwd=js, env=env, check=True, timeout=180)
    imported = subprocess.run([node, "--input-type=module", "--eval", "await import('./catalog-compiled/catalog-host.mjs')"],
                              cwd=js, env=env, input=b"", stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              check=True, timeout=180)
    if imported.stdout or imported.stderr:
        raise RuntimeError("Importing catalog host unexpectedly ran work")
    typed = subprocess.run([node, str(js / "catalog-compiled/catalog-host-demo.mjs")], cwd=js, env=env,
                           input=b"", stdout=subprocess.PIPE, check=True, timeout=180)
    if b"PASS typed catalog: two turns, verified reopen receipts" not in typed.stdout:
        raise RuntimeError("Typed catalog host assertions did not complete")
    print("PASS installed strict TypeScript catalog host, receipt checks and offline refusals")
    print("PASS installed Python, JavaScript and C# catalog examples and redirected live refusal")
