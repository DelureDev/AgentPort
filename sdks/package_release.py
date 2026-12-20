"""Build and check the complete AgentPort SDK set from a single native CI run."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VER = "0.2.0"
TARGETS = {
    "win-x64": "win_amd64",
    "osx-arm64": "macosx_11_0_arm64",
    "linux-x64": "manylinux_2_35_x86_64",
    "linux-arm64": "manylinux_2_35_aarch64",
}
NOTICES = "THIRD_PARTY_NOTICES.md"
NPM = f"agentport-connector-{VER}.tgz"
NUGET = f"AgentPort.{VER}.nupkg"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def executable(rid):
    return "agentport-core.exe" if rid == "win-x64" else "agentport-core"


def wheel(rid):
    return f"agentport-{VER}-py3-none-{TARGETS[rid]}.whl"


def check_machine(rid, data):
    require(len(data) > 1024 * 1024, f"{rid}: missing release binary")
    if rid == "win-x64":
        offset = int.from_bytes(data[60:64], "little")
        valid = data[:2] == b"MZ" and data[offset:offset+6] == b"PE\0\0\x64\x86"
    elif rid == "osx-arm64":
        valid = data[:8] == b"\xcf\xfa\xed\xfe\x0c\0\0\x01"
    else:
        valid = (data[:6] == b"\x7fELF\x02\x01" and
                 int.from_bytes(data[18:20], "little") == (183 if rid == "linux-arm64" else 62))
    require(valid, f"{rid}: wrong operating system or architecture")


def run(*args):
    subprocess.run([str(s) for s in args], cwd=ROOT, check=True)


def build(cores, output):
    require(not output.exists() or not list(output.iterdir()), "Choose an empty output directory")
    output.mkdir(parents=True, exist_ok=True)
    for rid in TARGETS:
        check_machine(rid, (cores / rid / executable(rid)).read_bytes())
    notices = cores / NOTICES
    run(sys.executable, "sdks/notices.py", "--manifest", "core/Cargo.toml", "--output", notices)
    shutil.copyfile(notices, output / NOTICES)
    for rid, target in TARGETS.items():
        binary = cores / rid / executable(rid)
        run(sys.executable, "sdks/python/build_wheel.py", "--binary", binary,
            "--notices", notices, "--target", target, "--output", output)
    npm = shutil.which("npm.cmd" if os.name == "nt" else "npm")
    require(npm, "npm required")
    run(npm, "--prefix", "sdks/typescript", "run", "pack:native", "--",
        "--binaries", cores, "--output", output)
    run("dotnet", "pack", "sdks/dotnet/AgentPort/AgentPort.csproj", "-c", "Release",
        "-o", output, f"-p:CoreBinaries={cores}")
    verify(output, cores)
    (output / "SHA256SUMS").write_text(checksums(output), encoding="ascii", newline="\n")


def checksums(output):
    return "".join(f"{sha256(p.read_bytes()).hexdigest()}  {p.name}\n"
                   for p in sorted(output.iterdir(), key=lambda p: p.name)
                   if p.name != "SHA256SUMS")


def verify(output, cores=None):
    files = {wheel(rid) for rid in TARGETS} | {NOTICES, NPM, NUGET}
    if cores is None:
        files.add("SHA256SUMS")
    require({p.name for p in output.iterdir()} == files, "Unexpected release file set")
    if cores is None:
        require((output / "SHA256SUMS").read_text(encoding="ascii") == checksums(output), "Checksum mismatch")
    notices = (output / NOTICES).read_bytes()
    require(b"No uncovered license/notice sources detected" in notices, "Missing license sources")
    with tarfile.open(output / NPM, "r:gz") as tgz, zipfile.ZipFile(output / NUGET) as nuget:
        def npm_file(path):
            member = tgz.getmember("package/" + path)
            require(member.isfile(), "Expected an ordinary npm file")
            return tgz.extractfile(member).read()
        expected = {"package/" + name for name in [
            "package.json", "README.md", "LICENSE", NOTICES, "dist/index.js", "dist/index.d.ts",
            *[f"native/{rid}/{executable(rid)}" for rid in TARGETS],
        ]}
        require(sorted(tgz.getnames()) == sorted(expected), "Unexpected npm entries")
        manifest = json.loads(npm_file("package.json"))
        require(manifest["version"] == VER and manifest["name"] == "@agentport/connector"
                and not manifest.get("scripts") and not manifest.get("dependencies"), "Unexpected npm metadata")
        require(npm_file(NOTICES) == nuget.read(NOTICES) == notices, "Incorrect notices")
        require("lib/net8.0/AgentPort.dll" in nuget.namelist(), "Missing assembly")
        require(npm_file("LICENSE") == nuget.read("LICENSE") == (ROOT / "LICENSE").read_bytes(), "License mismatch")
        native = {f"runtimes/{rid}/native/{executable(rid)}" for rid in TARGETS}
        require({p for p in nuget.namelist() if p.startswith("runtimes/")} == native, "Unexpected NuGet runtimes")
        for rid in TARGETS:
            name = executable(rid)
            with zipfile.ZipFile(output / wheel(rid)) as whl:
                info = f"agentport-{VER}.dist-info"
                binary = f"agentport/bin/{name}"
                require(whl.read(info + "/licenses/" + NOTICES) == notices, "Incorrect wheel notices")
                require(whl.read(info + "/licenses/LICENSE") == npm_file("LICENSE"), "Incorrect wheel license")
                require(whl.getinfo(binary).external_attr >> 16 & 0o100, "Wheel core missing execute permission")
                data = whl.read(binary)
                check_machine(rid, data)
                require(data == nuget.read(f"runtimes/{rid}/native/{name}") ==
                        npm_file(f"native/{rid}/{name}"), f"Core mismatch for {rid}")
                if cores is not None:
                    require(data == (cores / rid / name).read_bytes(), f"Source mismatch for {rid}")
                print(f"PASS {rid} identical in three SDKs, SHA256 {sha256(data).hexdigest()}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cores", type=Path, default=ROOT / "out/cores")
    parser.add_argument("--output", type=Path, default=ROOT / "out/packages")
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    if args.verify_only:
        verify(args.output.resolve())
    else:
        build(args.cores.resolve(strict=True), args.output.resolve())
