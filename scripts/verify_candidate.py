"""Verify signed candidate assets against a trusted tagged checkout. No sign-in."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import urllib.request

from release_ci import MAX_ARCHIVE, REPO, ROOT, git, package_names, packages, require


DESCRIPTOR = "release/agentport-candidate.json"
MANIFEST = "agentport-release.json"
PROOFS = {MANIFEST, "agentport-release.sig"}


def candidate_tag():
    require(packages.python_version(packages.VER) != packages.VER, "Expected a release candidate")
    return "v" + packages.VER


def encode(value):
    return (json.dumps(value, sort_keys=True, indent=2) + "\n").encode("utf-8")


def ordinary(path):
    require(path.is_file() and not path.is_symlink(), "Expected an ordinary candidate file")
    return path.read_bytes()


def bind(out, *, write=False):
    """The review commit only pins a signed manifest. Stable downloads stay put."""
    candidate_tag()
    proof = ordinary(out / "proofs" / MANIFEST)
    data = json.loads(proof)
    require(data["project"] == "AgentPort" and data["schema"] == 1
            and data["version"] == packages.VER and re.fullmatch("[0-9a-f]{40}", data["source"]),
            "Wrong signed candidate identity")
    expected = encode({"schema": 1, "project": "AgentPort", "channel": "rc", "version": packages.VER,
                       "source": data["source"], "manifestSha256": hashlib.sha256(proof).hexdigest()})
    path = ROOT / DESCRIPTOR
    require(not path.parent.is_symlink() and path.parent.resolve().parent == ROOT.resolve(),
            "Invalid candidate directory")
    if write:
        path.parent.mkdir(exist_ok=True)
        with path.open("xb") as file:
            file.write(expected)
    require(ordinary(path) == expected, "Candidate descriptor differs from the signed manifest")
    return data["source"]


def check_revision(revision, source):
    require(re.fullmatch("[a-f0-9]{40}", revision) and re.fullmatch("[a-f0-9]{40}", source)
            and git("rev-list", "--parents", "--max-count=1", "HEAD") == f"{revision} {source}"
            and git("diff", "--no-renames", "--name-status", source, revision) == "A\t" + DESCRIPTOR
            and re.fullmatch(r"100644 blob [0-9a-f]{40}\t" + re.escape(DESCRIPTOR),
                             git("ls-tree", revision, "--", DESCRIPTOR)),
            "Candidate must add only the descriptor on top of its signed source")


def verify_packages(out):
    """Verify every file and every embedded Core before any consumer executes."""
    subprocess.run(["node", "scripts/verify_release.mjs", "--out", out, "--packages"],
                   cwd=ROOT, check=True)
    source = bind(out)
    data = json.loads(ordinary(out / "proofs" / MANIFEST))
    packages.validate_source_versions()
    require(isinstance(data.get("cores"), dict), "Missing signed Core digests")
    packages.verify(out / "packages", expected_cores=data["cores"])
    packages.verify_quickstarts(out / "packages")
    return source


def fetch(url, maximum):
    with urllib.request.urlopen(url, timeout=90) as response:
        payload = response.read(maximum + 1)
    require(len(payload) <= maximum, "Oversized candidate download")
    return payload


def download(out, revision):
    """Use fixed public URLs and a bounded exact inventory, never metadata paths."""
    tag = candidate_tag()
    info = json.loads(fetch(f"https://api.github.com/repos/{REPO}/releases/tags/{tag}", 2 * 1024 * 1024))
    require(info["tag_name"] == tag and info["target_commitish"] == revision and info["draft"] is False
            and info["prerelease"] is True and info["published_at"] and info["immutable"] is True,
            "Expected an immutable published prerelease at the reviewed commit")
    names = {Path(p).name: p for p in package_names()}
    names.update({n: "proofs/" + n for n in PROOFS})
    assets = info["assets"]
    require(len(assets) == len(names) == 16 and {a["name"] for a in assets} == names.keys(),
            "Missing or unexpected candidate assets")
    require(all(a["state"] == "uploaded" and type(a["size"]) is int and a["size"] > 0
                and re.fullmatch("sha256:[0-9a-f]{64}", a["digest"] or "") for a in assets)
            and sum(a["size"] for a in assets) <= MAX_ARCHIVE, "Invalid candidate metadata")
    out.mkdir()
    for asset in assets:
        name = asset["name"]
        data = fetch(f"https://github.com/{REPO}/releases/download/{tag}/{name}", asset["size"])
        require(len(data) == asset["size"] and "sha256:" + hashlib.sha256(data).hexdigest() == asset["digest"],
                f"Invalid candidate bytes for {name}")
        path = out / names[name]
        path.parent.mkdir(exist_ok=True)
        with path.open("xb") as file:
            file.write(data)


def checkout():
    tag = candidate_tag()
    revision = git("rev-parse", "HEAD")
    ref = "refs/tags/" + tag
    require(git("cat-file", "-t", ref) == "tag" and git("rev-parse", ref + "^{}") == revision
            and not git("status", "--porcelain", "--untracked-files=no"),
            "Use the clean annotated candidate tag")
    if os.environ.get("GITHUB_ACTIONS") == "true":
        require(os.environ["GITHUB_REPOSITORY"] == REPO and os.environ["GITHUB_SHA"] == revision
                and os.environ["GITHUB_REF"] == ref and os.environ["GITHUB_EVENT_NAME"] == "workflow_dispatch",
                "Unexpected candidate workflow checkout")
    return revision


def public(out):
    revision = checkout()
    download(out, revision)
    source = verify_packages(out)
    check_revision(revision, source)
    subprocess.run([sys.executable, "sdks/verify_install.py", "--agent", out / "packages"],
                   cwd=ROOT, check=True)
    subprocess.run([sys.executable, "scripts/check_live.py", "--offline", "--packages", out / "packages"],
                   cwd=ROOT, check=True)
    print("PASS signed public prerelease and installed SDKs", revision)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--public", action="store_true", help="Download and test the public candidate in temporary storage")
    mode.add_argument("--out", type=Path, help="Verify existing packages and proofs without installing or downloading")
    args = parser.parse_args()
    if args.public:
        with tempfile.TemporaryDirectory(prefix="agentport-public-rc-") as directory:
            public(Path(directory) / "download")
    else:
        revision = checkout()
        source = verify_packages(args.out.resolve(strict=True))
        check_revision(revision, source)
        print("PASS signed candidate inventory, descriptor and embedded Core hashes", revision)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(f"STOP {error}")
