"""Prepare registry-shaped npm archives locally; never contacts or uploads to a registry.

python sdks/stage_npm.py PACKAGES OUTPUT [--smoke]
PACKAGES must be a complete, verified offline release set. OUTPUT must be empty.
The original per-platform archives are never modified. --smoke requires Node 22+,
Python and the repository's installed TypeScript compiler; it uses only local files.
"""
import argparse
import copy
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

import package_release as release

ROOT = Path(__file__).resolve().parents[1]
FACADE = """// Select exactly one installed platform package; no download or executable override.
const hosts = { 'win32-x64': 'win-x64', 'darwin-arm64': 'osx-arm64',
  'linux-x64': 'linux-x64', 'linux-arm64': 'linux-arm64' };
const rid = hosts[`${process.platform}-${process.arch}`];
if (!rid) throw new Error('AgentPort: unsupported platform');
let sdk;
try { sdk = await import(`@agentport/connector-${rid}`); }
catch { throw new Error(`AgentPort: matching platform package unavailable (${rid}); reinstall with optional dependencies enabled`); }
export const { AgentPort, AgentPortError } = sdk;
"""


def write_archive(path, entries):
    """Write regular files only, preserving executable bits without extracting input."""
    with tarfile.open(path, "w:gz") as archive:
        for name, (data, mode) in sorted(entries.items()):
            info = tarfile.TarInfo("package/" + name)
            info.size, info.mode = len(data), mode
            archive.addfile(info, io.BytesIO(data))


def read_archive(path):
    with tarfile.open(path, "r:gz") as archive:
        return {member.name.removeprefix("package/"): (archive.extractfile(member).read(), member.mode)
                for member in archive.getmembers() if member.isfile()}


def stage(packages, output):
    packages, output = Path(packages).resolve(), Path(output).resolve()
    release.verify(packages)
    release.require(not output.exists() or output.is_dir() and not any(output.iterdir()),
                    "Choose an empty staging directory")
    staged = {}
    common = None
    for rid in release.TARGETS:
        entries = read_archive(packages / release.npm_archive(rid))
        manifest = json.loads(entries["package.json"][0])
        # Verified input has no required deps or scripts. Reject other mechanisms
        # that could turn a platform archive into a dependency installer.
        for key in ("optionalDependencies", "peerDependencies", "bundledDependencies", "bundleDependencies"):
            release.require(not manifest.get(key), "Unexpected platform dependencies")
        manifest["name"] = "@agentport/connector-" + rid
        entries["package.json"] = (json.dumps(manifest, indent=2).encode() + b"\n", 0o644)
        staged[f"agentport-connector-{rid}-{release.VER}.tgz"] = entries
        shared = {key: entries[key] for key in ("dist/index.d.ts", "LICENSE", release.NOTICES)}
        if common is not None:
            release.require(all(common[k][0] == shared[k][0] for k in shared), "Platform declarations or licenses differ")
        common = shared
    facade = {
        **{key: manifest[key] for key in ("description", "repository", "homepage", "bugs") if key in manifest},
        "name": "@agentport/connector", "version": release.VER, "type": "module",
        "main": "./dist/index.js", "types": "./dist/index.d.ts",
        "exports": {".": {"types": "./dist/index.d.ts", "import": "./dist/index.js"}},
        "engines": {"node": ">=22"}, "license": "MIT",
        "optionalDependencies": {"@agentport/connector-" + rid: release.VER for rid in release.TARGETS},
    }
    entries = copy.copy(common)
    entries.update({"package.json": (json.dumps(facade, indent=2).encode() + b"\n", 0o644),
                    "dist/index.js": (FACADE.encode(), 0o644),
                    "README.md": (b"# AgentPort registry facade\n\nRequires Node 22+. Keep optional dependencies enabled.\n"
                                  b"Loads only the installed matching platform package; no install hooks or runtime downloads.\n"
                                  b"For a single offline archive, use the original per-platform release instead.\n"
                                  b"MCP guide: https://github.com/DelureDev/AgentPort/blob/main/docs/MCP.md\n", 0o644)})
    staged[f"agentport-connector-{release.VER}.tgz"] = entries
    output.mkdir(parents=True, exist_ok=True)
    for name, entries in staged.items():
        write_archive(output / name, entries)
    (output / "SHA256SUMS").write_text(release.checksums(output), encoding="ascii", newline="\n")
    return output


def smoke(output):
    npm = shutil.which("npm.cmd" if os.name == "nt" else "npm")
    node = shutil.which("node")
    compiler = ROOT / "sdks/typescript/node_modules/typescript/bin/tsc"
    release.require(npm and node and compiler.is_file(), "Need npm, Node 22+ and installed TypeScript development compiler")
    host = json.loads(subprocess.check_output([node, "-p", "JSON.stringify([process.platform,process.arch])"], text=True))
    rid = next((rid for rid, pair in release.NPM_HOSTS.items() if list(pair) == host), None)
    release.require(rid, "Unsupported smoke host")
    release.require(int(subprocess.check_output([node, "--version"], text=True).lstrip('v').split('.')[0]) >= 22, "Node 22+ required")
    with tempfile.TemporaryDirectory(prefix="agentport-registry-") as temporary:
        root = Path(temporary)
        env = {k: v for k, v in os.environ.items() if not k.upper().startswith('NPM_CONFIG_') and k.upper() != 'NODE_OPTIONS'}
        for key, relative in {
            "HOME": "home", "USERPROFILE": "home", "APPDATA": "home/AppData/Roaming",
            "LOCALAPPDATA": "home/AppData/Local", "XDG_CONFIG_HOME": "home/.config",
            "XDG_DATA_HOME": "home/.local/share", "XDG_CACHE_HOME": "home/.cache",
        }.items():
            path = root / relative
            path.mkdir(parents=True, exist_ok=True)
            env[key] = str(path)
        env.update({"npm_config_cache": str(root / "cache"), "npm_config_userconfig": str(root / "npmrc"),
                    "npm_config_globalconfig": str(root / "global-npmrc"), "npm_config_update_notifier": "false"})
        def run(command):
            subprocess.run([str(x) for x in command], cwd=root, env=env, check=True, timeout=180)
        (root / "package.json").write_text('{"private":true,"type":"module"}', encoding="utf-8")
        run([npm, "install", "--offline", "--ignore-scripts", "--no-audit", "--no-fund", "--no-package-lock",
             output / f"agentport-connector-{rid}-{release.VER}.tgz", output / f"agentport-connector-{release.VER}.tgz"])
        for name in ("inventory.mjs", "inventory.mts", "mcp_inventory.py"):
            shutil.copyfile(ROOT / "examples" / name, root / name)
        config = root / "inventory.json"
        config.write_text(json.dumps({"memory": False, "mcpServers": {"inventory": {
            "command": str(Path(sys.executable).resolve()), "args": ["-I", str(root / "mcp_inventory.py")]}}}), encoding="utf-8")
        run([node, root / "inventory.mjs", config])
        run([node, compiler, "--strict", "--target", "ES2022", "--module", "NodeNext", "--moduleResolution", "NodeNext",
             "--outDir", root / "compiled", root / "inventory.mts"])
        run([node, root / "compiled/inventory.mjs", config])
        unsupported = subprocess.run([node, "--input-type=module", "-e",
            "Object.defineProperty(process,'platform',{value:'unsupported-test'}); await import('@agentport/connector');"],
            cwd=root, env=env, capture_output=True, text=True, timeout=30)
        release.require(unsupported.returncode != 0 and "unsupported platform" in unsupported.stderr,
                        "Unsupported host must fail before loading a package")
        # Missing native binary must retain the SDK's error; never substitute a core.
        binary = root / "node_modules/@agentport" / ("connector-" + rid) / "native" / rid / release.executable(rid)
        binary.unlink()
        run([node, "--input-type=module", "-e", "import {AgentPort} from '@agentport/connector'; "
             "const c=new AgentPort('Missing binary'); try { await c.getSession(); throw Error('unexpected success'); } "
             "catch(e) { if(e.code !== 'core_unavailable') throw e; } finally { await c.close(); }"])
        # Missing host package must fail; the facade cannot substitute another RID.
        shutil.rmtree(root / "node_modules/@agentport" / ("connector-" + rid))
        result = subprocess.run([node, "--input-type=module", "-e", "await import('@agentport/connector')"],
                                cwd=root, env=env, capture_output=True, text=True, timeout=30)
        release.require(result.returncode != 0 and "matching platform package unavailable" in result.stderr,
                        "Missing platform package should fail closed")
    print("PASS staged npm facade: offline JS/TS inventory, unsupported host, missing binary/package refusal")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("packages", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    output = stage(args.packages, args.output)
    if args.smoke:
        smoke(output)
    print(f"Prepared five local npm archives in {output}; nothing uploaded")


if __name__ == "__main__":
    main()
