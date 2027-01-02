"""Build/check 12 single-RID SDK archives from one trusted native release set."""
import argparse
from hashlib import sha256
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import zipfile
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
VER = json.loads((ROOT / "sdks/typescript/package.json").read_bytes())["version"]
TARGETS = {
    "win-x64": "win_amd64",
    "osx-arm64": "macosx_11_0_arm64",
    "linux-x64": "manylinux_2_35_x86_64",
    "linux-arm64": "manylinux_2_35_aarch64",
}
NPM_HOSTS = {"win-x64": ("win32", "x64"), "osx-arm64": ("darwin", "arm64"),
             "linux-x64": ("linux", "x64"), "linux-arm64": ("linux", "arm64")}
NOTICES = "THIRD_PARTY_NOTICES.md"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def python_version(version):
    """Only stable releases and numbered candidates are valid signing inputs."""
    component = r"(?:0|[1-9][0-9]*)"
    pattern = rf"({component}\.{component}\.{component})(?:-rc\.([1-9][0-9]*))?"
    match = re.fullmatch(pattern, version) if isinstance(version, str) else None
    require(match is not None, "Expected X.Y.Z or X.Y.Z-rc.N with a positive RC number")
    return match[1] + ("rc" + match[2] if match[2] else "")


PY_VER = python_version(VER)


def validate_source_versions(root=ROOT):
    """Check all build inputs while leaving public download pins independent."""
    import tomllib
    def read(path):
        return (root / path).read_text(encoding="utf-8")

    require(tomllib.loads(read("core/Cargo.toml"))["package"]["version"] == VER, "Core version mismatch")
    locked = tomllib.loads(read("core/Cargo.lock"))["package"]
    require([p["version"] for p in locked if p["name"] == "agentport-core"] == [VER],
            "Core lock version mismatch")
    npm = json.loads(read("sdks/typescript/package.json"))
    lock = json.loads(read("sdks/typescript/package-lock.json"))
    require(npm["version"] == lock["version"] == lock["packages"][""]["version"] == VER,
            "Node version mismatch")
    project = ET.fromstring(read("sdks/dotnet/AgentPort/AgentPort.csproj"))
    require([v.text for v in project.findall("./PropertyGroup/Version")] == [VER],
            ".NET version mismatch")
    host = ET.fromstring(read("examples/agent-sessions/Catalog.csproj"))
    require([v.get("Version") for v in host.findall("./ItemGroup/PackageReference")
             if v.get("Include") == "AgentPort.$(NETCoreSdkRuntimeIdentifier)"] == [f"[{VER}]"],
            "Local example version mismatch")
    package = read("sdks/python/agentport/__init__.py")
    require(re.findall(r"^__version__ = '([^']+)'$", package, re.M) == [PY_VER], "Python version mismatch")


def executable(rid):
    return "agentport-core.exe" if rid == "win-x64" else "agentport-core"


def wheel(rid):
    return f"agentport-{PY_VER}-py3-none-{TARGETS[rid]}.whl"


def npm_archive(rid):
    return f"agentport-connector-{VER}-{rid}.tgz"


def nuget_archive(rid):
    return f"AgentPort.{rid}.{VER}.nupkg"


def check_machine(rid, data):
    require(len(data) > 1024 * 1024, f"{rid}: missing release binary")
    if rid == "win-x64":
        offset = int.from_bytes(data[60:64], "little") if len(data) >= 64 else 0
        valid = offset >= 64 and data[:2] == b"MZ" and data[offset:offset+6] == b"PE\0\0\x64\x86"
    elif rid == "osx-arm64":
        valid = data[:8] == b"\xcf\xfa\xed\xfe\x0c\0\0\x01"
    else:
        valid = (len(data) >= 20 and data[:6] == b"\x7fELF\x02\x01" and
                 int.from_bytes(data[18:20], "little") == (183 if rid == "linux-arm64" else 62))
    require(valid, f"{rid}: wrong operating system or architecture")


def validate_cores(cores):
    expected = {f"{rid}/{executable(rid)}" for rid in TARGETS}
    actual = {p.relative_to(cores).as_posix() for p in cores.rglob('*') if p.is_file()}
    require(actual - {NOTICES} == expected, "Expected exactly four RID source cores")
    require(not any(p.is_symlink() for p in cores.rglob('*')), "Source cores must be ordinary files")
    for rid in TARGETS:
        check_machine(rid, (cores / rid / executable(rid)).read_bytes())


def run(*args):
    subprocess.run([str(s) for s in args], cwd=ROOT, check=True)


def build(cores, output):
    validate_source_versions()
    require(not output.exists() or not list(output.iterdir()), "Choose an empty output directory")
    validate_cores(cores)
    output.mkdir(parents=True, exist_ok=True)
    notices = output / NOTICES
    run(sys.executable, "sdks/notices.py", "--manifest", "core/Cargo.toml", "--output", notices)
    npm = shutil.which("npm.cmd" if os.name == "nt" else "npm")
    require(npm, "npm required")
    for rid, target in TARGETS.items():
        binary = cores / rid / executable(rid)
        run(sys.executable, "sdks/python/build_wheel.py", "--binary", binary,
            "--notices", notices, "--target", target, "--output", output)
        run(npm, "--prefix", "sdks/typescript", "run", "pack:native", "--",
            "--binaries", cores, "--notices", notices, "--rid", rid, "--output", output)
        run("dotnet", "pack", "sdks/dotnet/AgentPort/AgentPort.csproj", "-c", "Release",
            "-o", output, f"-p:CoreBinaries={cores}", f"-p:CoreRid={rid}", f"-p:CoreNotices={notices}")
    verify(output, cores)
    verify_quickstarts(output)
    (output / "SHA256SUMS").write_text(checksums(output), encoding="ascii", newline="\n")


def verify_quickstarts(output):
    """Check release docs against the reviewed source at packaging/signing time."""
    readmes = {sdk: (ROOT / "sdks" / sdk / "README.md").read_bytes()
               for sdk in ("python", "typescript", "dotnet")}
    for rid in TARGETS:
        with zipfile.ZipFile(output / wheel(rid)) as whl:
            metadata = whl.read(f"agentport-{PY_VER}.dist-info/METADATA")
            require(metadata.partition(b"\n\n")[2] == readmes["python"].replace(b"\r\n", b"\n"),
                    f"{rid}: Python quickstart mismatch")
        with zipfile.ZipFile(output / nuget_archive(rid)) as package:
            require(package.read("README.md") == readmes["dotnet"], f"{rid}: .NET quickstart mismatch")
        with tarfile.open(output / npm_archive(rid), "r:gz") as tgz:
            member = tgz.getmember("package/README.md")
            require(member.isfile() and tgz.extractfile(member).read() == readmes["typescript"],
                    f"{rid}: Node quickstart mismatch")
    print("PASS all twelve packaged quickstarts match the reviewed SDK sources")


def checksums(output):
    return "".join(f"{sha256(p.read_bytes()).hexdigest()}  {p.name}\n"
                   for p in sorted(output.iterdir(), key=lambda p: p.name)
                   if p.name != "SHA256SUMS")


def verify(output, cores=None, *, expected_cores=None):
    if expected_cores is not None:
        require(set(expected_cores) == set(TARGETS) and all(
            isinstance(digest, str) and re.fullmatch("[a-f0-9]{64}", digest)
            for digest in expected_cores.values()), "Unexpected signed Core inventory")
    files = {name for rid in TARGETS for name in (wheel(rid), npm_archive(rid), nuget_archive(rid))} | {NOTICES}
    if cores is None:
        files.add("SHA256SUMS")
    else:
        validate_cores(cores)
    require({p.name for p in output.iterdir()} == files, "Unexpected release file set")
    if cores is None:
        require((output / "SHA256SUMS").read_text(encoding="ascii") == checksums(output), "Checksum mismatch")
    notices = (output / NOTICES).read_bytes()
    require(b"No uncovered license/notice sources detected" in notices, "Missing license sources")
    for rid in TARGETS:
        verify_rid(output, rid, notices, cores,
                   expected_cores[rid] if expected_cores is not None else None)


def verify_local(output, rid):
    """Verify a complete three-SDK local build without relaxing release verification."""
    require(rid in TARGETS, "Unsupported local RID")
    files = {wheel(rid), npm_archive(rid), nuget_archive(rid), NOTICES, "LICENSE", "SHA256SUMS"}
    require({p.name for p in output.iterdir()} == files, "Unexpected local file set")
    require(all(p.is_file() and not p.is_symlink() for p in output.iterdir()), "Local artifacts must be ordinary files")
    require((output / "SHA256SUMS").read_text(encoding="ascii") == checksums(output), "Checksum mismatch")
    require((output / "LICENSE").read_bytes() == (ROOT / "LICENSE").read_bytes(), "License mismatch")
    notices = (output / NOTICES).read_bytes()
    require(b"No uncovered license/notice sources detected" in notices, "Missing license sources")
    verify_rid(output, rid, notices)


def verify_rid(output, rid, notices, cores=None, expected_digest=None):
    """Shared strict archive, metadata, legal-file and native-core checks."""
    name = executable(rid)
    with tarfile.open(output / npm_archive(rid), "r:gz") as tgz, zipfile.ZipFile(output / nuget_archive(rid)) as nuget, zipfile.ZipFile(output / wheel(rid)) as whl:
        def npm_file(path):
            member = tgz.getmember("package/" + path)
            require(member.isfile(), "Expected an ordinary npm file")
            return tgz.extractfile(member).read()
        expected = {"package/" + p for p in ["package.json", "README.md", "LICENSE", NOTICES,
                    "dist/index.js", "dist/index.d.ts", f"native/{rid}/{name}"]}
        require(sorted(tgz.getnames()) == sorted(expected), "Unexpected npm entries")
        manifest = json.loads(npm_file("package.json"))
        os_name, arch = NPM_HOSTS[rid]
        require(manifest["version"] == VER and manifest["name"] == "@agentport/connector"
                and manifest.get("os") == [os_name] and manifest.get("cpu") == [arch]
                and not manifest.get("scripts") and not manifest.get("dependencies"), "Unexpected npm metadata")
        require(npm_file(NOTICES) == nuget.read(NOTICES) == notices, "Incorrect notices")
        require("lib/net8.0/AgentPort.dll" in nuget.namelist(), "Missing assembly")
        require(npm_file("LICENSE") == nuget.read("LICENSE") == (ROOT / "LICENSE").read_bytes(), "License mismatch")
        native = f"runtimes/{rid}/native/{name}"
        allowed = {native, "lib/net8.0/AgentPort.dll", "LICENSE", "README.md", NOTICES,
                   "[Content_Types].xml", "_rels/.rels", f"AgentPort.{rid}.nuspec"}
        for path in nuget.namelist():
            require(path in allowed or path.startswith("package/services/metadata/core-properties/") and path.endswith(".psmdcp"), "Unexpected NuGet entry")
        require(len(nuget.namelist()) == len(set(nuget.namelist())), "Duplicate NuGet entry")
        metadata = ET.fromstring(nuget.read(f"AgentPort.{rid}.nuspec"))
        def field(key):
            return next((e.text for e in metadata.iter() if e.tag.split('}')[-1] == key), None)
        require(field('id') == f"AgentPort.{rid}" and field('version') == VER, "Unexpected NuGet metadata")
        require({p for p in nuget.namelist() if p.startswith("runtimes/")} == {native}, "Unexpected NuGet runtimes")
        info = f"agentport-{PY_VER}.dist-info"
        binary = f"agentport/bin/{name}"
        expected_wheel = {"agentport/__init__.py", "agentport/__main__.py", "agentport/_doctor.py", f"{info}/entry_points.txt", binary, *[f"{info}/{p}" for p in [
            "METADATA", "WHEEL", "RECORD", "licenses/LICENSE", f"licenses/{NOTICES}"]]}
        require(sorted(whl.namelist()) == sorted(expected_wheel), "Unexpected wheel entries")
        require(whl.read(info + "/entry_points.txt") == b"[console_scripts]\nagentport = agentport._doctor:main\n", "Incorrect doctor entry point")
        require(whl.read(info + "/licenses/" + NOTICES) == notices, "Incorrect wheel notices")
        require(whl.read(info + "/licenses/LICENSE") == npm_file("LICENSE"), "Incorrect wheel license")
        require(f"Version: {PY_VER}\n".encode() in whl.read(info + "/METADATA"), "Incorrect wheel version")
        require(f"Tag: py3-none-{TARGETS[rid]}\n".encode() in whl.read(info + "/WHEEL"), "Incorrect wheel target")
        require(whl.getinfo(binary).external_attr >> 16 & 0o100, "Wheel core missing execute permission")
        data = whl.read(binary)
        check_machine(rid, data)
        require(data == nuget.read(native) == npm_file(f"native/{rid}/{name}"), f"Core mismatch for {rid}")
        if expected_digest is not None:
            require(sha256(data).hexdigest() == expected_digest, f"Signed Core mismatch for {rid}")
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
        validate_source_versions()
        verify(args.output.resolve())
    else:
        build(args.cores.resolve(strict=True), args.output.resolve())
