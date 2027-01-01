"""Provenance checks shared by the Release workflow and the owner's machine."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "sdks"))
import package_release as packages

REPO = "DelureDev/AgentPort"
OWNER = REPO.split("/")[0]
NATIVE_INPUTS = ("core", ".cargo", "rust-toolchain*", ".github/workflows/native.yml",
                 ".github/workflows/release.yml", "scripts/release_ci.py")
TARGETS = tuple(packages.TARGETS)
MAX_ARCHIVE = 256 * 1024 * 1024


def require(condition, message):
    if not condition:
        raise ValueError(message)


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True, encoding="utf-8").strip()


def git(*args):
    return output("git", *args)


def api(path):
    return json.loads(output("gh", "api", f"repos/{REPO}/{path}"))


def run_id(value):
    require(re.fullmatch(r"[1-9][0-9]{0,18}", str(value)), "Invalid run ID")
    return int(value)


def trusted_run(run, number, source=None):
    """Only an owner-dispatched successful Release on main can supply bytes."""
    sha = run["head_sha"]
    require(run["id"] == run_id(number) and run["head_repository"]["full_name"] == REPO
            and run["repository"]["full_name"] == REPO and run["head_branch"] == "main"
            and run["actor"]["login"] == OWNER and run["triggering_actor"]["login"] == OWNER
            and run["path"] == ".github/workflows/release.yml"
            and run["event"] == "workflow_dispatch" and run["status"] == "completed"
            and run["conclusion"] == "success" and re.fullmatch("[0-9a-f]{40}", sha)
            and (source is None or sha == source), "Untrusted release run or wrong source")
    return sha


def same_native_inputs(source):
    require(re.fullmatch("[0-9a-f]{40}", source), "Invalid native source")
    # Missing history and changes to the build recipe both fail closed.
    git("merge-base", "--is-ancestor", source, "HEAD")
    require(not git("diff", "--name-only", source, "HEAD", "--", *NATIVE_INPUTS),
            "Native inputs changed. Start a fresh Release build.")


def candidate(number, source=None):
    number = run_id(number)
    path = f"actions/runs/{number}"
    actual = trusted_run(api(path), number, source)
    listing = api(path + "/artifacts?name=candidate")
    assets = [a for a in listing["artifacts"] if a["name"] == "candidate"]
    require(len(assets) == 1, "Missing or ambiguous Release candidate")
    asset = assets[0]
    require(not asset["expired"] and asset["workflow_run"]["id"] == number
            and asset["workflow_run"]["head_sha"] == actual
            and 0 < asset["size_in_bytes"] <= MAX_ARCHIVE
            and re.fullmatch(r"sha256:[a-f0-9]{64}", asset["digest"] or ""),
            "Expired or mismatched Release artifact")
    return actual, asset


def core_names():
    return {f"cores/{rid}/{packages.executable(rid)}" for rid in TARGETS}


def package_names():
    return {f"packages/{name}" for name in (
        packages.NOTICES, "SHA256SUMS",
        *(make(rid) for rid in TARGETS for make in
          (packages.wheel, packages.npm_archive, packages.nuget_archive)))}


def unpack(blob, asset, source, destination, *, cores_only=False):
    require(len(blob) == asset["size_in_bytes"]
            and "sha256:" + hashlib.sha256(blob).hexdigest() == asset["digest"],
            "Release artifact digest mismatch")
    with zipfile.ZipFile(io.BytesIO(blob)) as archive:
        members = [m for m in archive.infolist() if not m.is_dir()]
        expected = core_names() | package_names() | {"build.json"}
        require(len(members) == len(expected) and {m.filename for m in members} == expected
                and sum(m.file_size for m in members) <= MAX_ARCHIVE, "Unexpected candidate inventory")
        record = json.loads(archive.read("build.json"))
        require(record["source"] == source and record["run"] == asset["workflow_run"]["id"]
                and record["version"] == packages.VER, "Wrong release record")
        # Never pass archive-controlled paths or file attributes to extractall.
        for name in sorted(core_names() if cores_only else expected):
            path = destination / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as file:
                file.write(archive.read(name))
    packages.validate_cores(destination / "cores")
    return record


def download(number, destination, *, source=None, cores_only=False):
    actual, asset = candidate(number, source)
    if cores_only:
        same_native_inputs(actual)
    asset_id = run_id(asset["id"])
    blob = subprocess.check_output(["gh", "api", f"repos/{REPO}/actions/artifacts/{asset_id}/zip"], cwd=ROOT)
    record = unpack(blob, asset, actual, destination, cores_only=cores_only)
    print(f"Verified Release {number}, artifact {asset_id}, {asset['digest']}")
    return record


def prepare():
    env = os.environ
    source = git("rev-parse", "HEAD")
    require(env["GITHUB_REPOSITORY"] == REPO and env["GITHUB_REF"] == "refs/heads/main"
            and env["GITHUB_EVENT_NAME"] == "workflow_dispatch"
            and env["GITHUB_SHA"] == source, "Unexpected release checkout")
    out = ROOT / "out"
    number = run_id(env["GITHUB_RUN_ID"])
    prior = env.get("REUSE")
    if prior:
        donor = download(prior, out, cores_only=True)
    packages.validate_cores(out / "cores")
    record = {"source": source, "version": packages.VER, "run": number,
              "nativeRun": run_id(donor["nativeRun"]) if prior else number,
              "reusedFrom": run_id(prior) if prior else None}
    with (out / "build.json").open("x", encoding="utf-8") as file:
        json.dump(record, file, sort_keys=True)
    print(json.dumps(record))


def public_installation_checked(head, tree, tag, runs):
    """Only reuse the tagged public test for the identical PR merge tree."""
    return any(r["path"] == ".github/workflows/quickstart.yml"
               and r["event"] == "workflow_dispatch" and r["conclusion"] == "success"
               and r["head_branch"] == tag and r["head_sha"] == head
               and r["head_repository"]["full_name"] == REPO
               and r["repository"]["full_name"] == REPO
               and r["head_commit"]["tree_id"] == tree for r in runs)


def quickstart():
    # A missing proof, fork, API failure or a different merge tree runs the full matrix.
    checked = False
    try:
        if packages.python_version(packages.VER) == packages.VER and os.environ["GITHUB_REPOSITORY"] == REPO:
            head = os.environ["PR_HEAD"]
            require(re.fullmatch("[0-9a-f]{40}", head), "Invalid PR head")
            tree = git("rev-parse", "HEAD^{tree}")
            runs = api("actions/workflows/quickstart.yml/runs?event=workflow_dispatch&status=success"
                       f"&head_sha={head}")["workflow_runs"]
            tag = "v" + packages.VER
            if public_installation_checked(head, tree, tag, runs):
                published = api("releases/tags/" + tag)
                checked = (published["immutable"] and not published["draft"]
                           and not published["prerelease"] and published["target_commitish"] == head)
    except (ValueError, KeyError, TypeError, subprocess.CalledProcessError):
        print("No matching verified public installation. Running all platforms.")
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as file:
        print(f"checked={str(checked).lower()}", file=file)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("prepare", "quickstart"))
    args = parser.parse_args()
    (prepare if args.action == "prepare" else quickstart)()
