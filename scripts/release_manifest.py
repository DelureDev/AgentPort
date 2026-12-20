"""Bind a complete, verified SDK set and the four originating cores to a source commit."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "sdks"))
import package_release as release


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def digest(path):
    release.require(path.is_file() and not path.is_symlink(), "Expected an ordinary release file")
    return sha256(path.read_bytes()).hexdigest()


def manifest(source):
    release.require(re.fullmatch("[0-9a-f]{40}", source), "Expected the full package workflow commit")
    release.require(git("rev-parse", "--verify", source + "^{commit}") == source, "Unknown source")
    release.require(not git("status", "--porcelain", "--untracked-files=no"), "Clean tracked checkout required")
    release.require(not git("diff", "--name-only", source, "HEAD", "--", "core", "sdks", "examples",
                            ".github/workflows/native.yml", ".github/workflows/packages.yml", "LICENSE"),
                    "Checkout differs from package inputs")
    with (ROOT / "core/Cargo.toml").open("rb") as f:
        release.require(tomllib.load(f)["package"]["version"] == release.VER, "Core version mismatch")
    packages, cores = ROOT / "out/packages", ROOT / "out/cores"
    release.validate_cores(cores)
    files = {f.name: digest(f) for f in packages.iterdir()}
    native = {rid: digest(cores / rid / release.executable(rid)) for rid in release.TARGETS}
    release.verify(packages)
    release.verify_quickstarts(packages)
    for rid in release.TARGETS:
        release.verify_rid(packages, rid, (packages / release.NOTICES).read_bytes(), cores)
    release.require(files == {f.name: digest(f) for f in packages.iterdir()}, "Packages changed during verification")
    release.require(native == {rid: digest(cores / rid / release.executable(rid)) for rid in release.TARGETS},
                    "Core changed during verification")
    return {"schema": 1, "project": "AgentPort", "version": release.VER, "source": source,
            "files": files, "cores": native}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source")
    record = manifest(parser.parse_args().source)
    dest = ROOT / "out/proofs/agentport-release.json"
    dest.parent.mkdir(parents=True, exist_ok=True)
    with dest.open("x", encoding="utf-8", newline="\n") as f:
        json.dump(record, f, sort_keys=True, indent=2)
        f.write("\n")
