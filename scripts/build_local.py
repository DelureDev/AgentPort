"""Build release-style SDK packages for this host only; never signs in or publishes."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "sdks"))
import package_release as release
from verify_install import host_rid


def run(*args, env=None, capture=False):
    return subprocess.run([str(x) for x in args], cwd=ROOT, env=env, check=True,
                          stdout=subprocess.PIPE if capture else None)


def built_binary(messages, rid):
    # Cargo can add a target triple directory, even on a native build.
    paths = []
    for line in messages.splitlines():
        event = json.loads(line)
        if (event.get("reason") == "compiler-artifact" and event.get("executable")
                and event["target"]["name"] == "agentport-core" and "bin" in event["target"]["kind"]):
            paths.append(Path(event["executable"]))
    release.require(len(paths) == 1 and paths[0].name == release.executable(rid),
                    "Expected one Cargo executable for the current host")
    return paths[0]


def verify_local(output, rid, sdks, binary):
    expected = {release.NOTICES, "LICENSE"}
    notices = (output / release.NOTICES).read_bytes()
    license = (ROOT / "LICENSE").read_bytes()
    release.require(b"No uncovered license/notice sources detected" in notices, "Incomplete notices")
    release.require((output / "LICENSE").read_bytes() == license, "Incorrect license")
    for sdk in sdks:
        name = {"python": release.wheel, "node": release.npm_archive, "dotnet": release.nuget_archive}[sdk](rid)
        expected.add(name)
        if sdk == "node":
            with tarfile.open(output / name) as archive:
                def read(path):
                    member = archive.getmember("package/" + path)
                    release.require(member.isfile(), "Non-file package entry")
                    return archive.extractfile(member).read()
                actual = read(f"native/{rid}/{release.executable(rid)}")
                release.require(read("LICENSE") == license and read(release.NOTICES) == notices, "Incorrect legal files")
        else:
            with zipfile.ZipFile(output / name) as archive:
                prefix = f"agentport-{release.PY_VER}.dist-info/licenses/" if sdk == "python" else ""
                release.require(archive.read(prefix + "LICENSE") == license and archive.read(prefix + release.NOTICES) == notices, "Incorrect legal files")
                path = f"agentport/bin/{release.executable(rid)}" if sdk == "python" else f"runtimes/{rid}/native/{release.executable(rid)}"
                actual = archive.read(path)
        release.require(actual == binary, "Packaged native core mismatch")
    release.require({p.name for p in output.iterdir()} == expected, "Unexpected local output files")


def build(sdk):
    release.require(sys.version_info >= (3, 11), "Python 3.11+ required")
    release.validate_source_versions()
    rid = host_rid()
    selected = ["python", "node", "dotnet"] if sdk == "all" else [sdk]
    release.require(shutil.which("cargo") and shutil.which("rustc"), "Install Rust and Cargo first")
    npm = shutil.which("npm.cmd" if os.name == "nt" else "npm")
    if "node" in selected:
        release.require(npm and shutil.which("node"), "Install Node 22+ and npm first")
        release.require(int(subprocess.check_output(["node", "--version"], text=True).strip().lstrip("v").split(".")[0]) >= 22, "Node 22+ required")
    if "dotnet" in selected:
        requirement = "Install .NET SDK 8.0.x first (required by global.json)"
        release.require(shutil.which("dotnet"), requirement)
        versions = subprocess.check_output(["dotnet", "--list-sdks"], text=True)
        release.require(re.search(r"^8\.0\.\d+ \[", versions, re.MULTILINE), requirement)
    output = ROOT / "out/local"
    release.require(not output.exists() or not list(output.iterdir()), "out/local must be empty; move previous artifacts before rebuilding")
    with tempfile.TemporaryDirectory(prefix="agentport-build-") as temporary:
        work = Path(temporary)
        env = os.environ.copy()
        if not env.get("CARGO_TARGET_DIR"):
            env["CARGO_TARGET_DIR"] = str(work / "target")
        else:
            env["CARGO_TARGET_DIR"] = str(Path(env["CARGO_TARGET_DIR"]).resolve())
        result = run("cargo", "build", "--release", "--locked", "--manifest-path", "core/Cargo.toml",
                     "--bin", "agentport-core", "--message-format=json-render-diagnostics", env=env, capture=True)
        binary = built_binary(result.stdout, rid)
        data = binary.read_bytes()
        release.check_machine(rid, data)
        cores = work / "cores"
        (cores / rid).mkdir(parents=True)
        # Cargo can replace the executable when another feature build starts.
        # All packagers must consume the exact bytes that passed check_machine.
        snapshot = cores / rid / binary.name
        snapshot.write_bytes(data)
        snapshot.chmod(0o755)
        staging = work / "packages"
        staging.mkdir()
        notices = staging / release.NOTICES
        run(sys.executable, "sdks/notices.py", "--manifest", "core/Cargo.toml", "--output", notices, env=env)
        shutil.copy2(ROOT / "LICENSE", staging / "LICENSE")
        if "python" in selected:
            run(sys.executable, "sdks/python/build_wheel.py", "--binary", snapshot, "--notices", notices, "--target", release.TARGETS[rid], "--output", staging)
        if "node" in selected:
            run(npm, "--prefix", "sdks/typescript", "ci", "--ignore-scripts")
            run(npm, "--prefix", "sdks/typescript", "run", "pack:native", "--", "--binaries", cores, "--notices", notices, "--rid", rid, "--output", staging)
        if "dotnet" in selected:
            run("dotnet", "pack", "sdks/dotnet/AgentPort/AgentPort.csproj", "-c", "Release", "-o", staging,
                f"-p:CoreBinaries={cores}", f"-p:CoreRid={rid}", f"-p:CoreNotices={notices}",
                f"-p:BaseIntermediateOutputPath={work / 'obj'}/", f"-p:BaseOutputPath={work / 'bin'}/")
        verify_local(staging, rid, selected, data)
        (staging / "SHA256SUMS").write_text(release.checksums(staging), encoding="ascii", newline="\n")
        output.mkdir(parents=True, exist_ok=True)
        for path in staging.iterdir():
            shutil.copy2(path, output / path.name)
    print("PASS host packages and SHA256SUMS in out/local")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", choices=("python", "node", "dotnet", "all"), default="python")
    args = parser.parse_args()
    try:
        build(args.sdk)
    except ValueError as error:
        print("STOP", str(error), file=sys.stderr)
        return 1
    except (OSError, subprocess.SubprocessError):
        print("STOP local build failed. Check prerequisites and build output above; use an empty out/local.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
