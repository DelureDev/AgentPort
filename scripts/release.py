"""Coordinate a reviewed GitHub release from a dedicated Windows checkout."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

import verify_candidate as rc

from release_ci import (ROOT, OWNER, REPO, api, candidate, download, git, output, packages,
                        require, run_id, package_names)

VERSION = packages.VER
TAG = "v" + VERSION
IS_RC = packages.python_version(VERSION) != VERSION
BRANCH = f"release/{VERSION}-" + ("candidate" if IS_RC else "downloads")
OUT = ROOT / "out"
MANIFEST = "agentport-release.json"
PROOFS = {MANIFEST, "agentport-release.sig"}
PINS = ("scripts/get_sdk.mjs", "scripts/get_sdk.test.mjs", "examples/requirements.txt",
        "examples/FirstChat.csproj")
URL = f"https://github.com/{REPO}"


def run(*args, **kwargs):
    subprocess.run(args, cwd=ROOT, check=True, **kwargs)


def dispatch(workflow, ref, **inputs):
    flags = [s for key, value in inputs.items() if value for s in ("-f", f"{key}={value}")]
    link = output("gh", "workflow", "run", workflow + ".yml", "--repo", REPO, "--ref", ref, *flags)
    match = re.fullmatch(re.escape(URL) + r"/actions/runs/([0-9]+)", link)
    require(match, "Missing dispatch URL. Check Actions before dispatching again.")
    print(link, flush=True)
    return run_id(match[1])


def wait_for(number, workflow, ref, sha):
    # Check the completed API record even when the CLI reports a successful dispatch.
    for _ in range(240):
        info = api(f"actions/runs/{number}")
        require(info["head_sha"] == sha and info["head_branch"] == ref
                and info["head_repository"]["full_name"] == REPO
                and info["path"] == f".github/workflows/{workflow}.yml"
                and info["event"] == "workflow_dispatch", "Unexpected Actions run")
        if info["status"] == "completed":
            require(info["conclusion"] == "success", f"Check failed. Inspect Actions run {number}")
            return
        time.sleep(15)
    raise ValueError(f"Timed out waiting for run {number}. Check Actions before resuming.")


def digest(path):
    require(path.is_file() and not path.is_symlink(), "Expected an ordinary release file")
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pin_text(files, proof):
    """Pure transformation. Reject incomplete, ambiguous or stale templates."""
    data = json.loads(proof)
    version = data["version"]
    require(version == VERSION and re.fullmatch(r"\d+\.\d+\.\d+", version)
            and re.fullmatch("[a-f0-9]{40}", data["source"]), "Unexpected signed version or source")
    result = files.copy()
    helper, tests, requirements, project = PINS
    matches = re.findall(r"^const published = '(\d+\.\d+\.\d+)';$", files[helper], re.M)
    require(len(matches) == 1, "Expected one published version")
    old = matches[0]
    for name in PINS:
        require(old in files[name], f"Missing previous version in {name}")
        result[name] = files[name].replace(old, version)
    for field, value in (("source", data["source"]), ("manifestHash", hashlib.sha256(proof).hexdigest())):
        result[helper], count = re.subn(rf"^const {field} = '[a-f0-9]+';$",
                                        f"const {field} = '{value}';", result[helper], flags=re.M)
        require(count == 1, f"Missing or ambiguous {field}")
    expected = {packages.wheel(rid) for rid in packages.TARGETS}
    found = set()

    def pin(match):
        name = match[2]
        require(name in expected and name not in found, "Unexpected wheel pin")
        found.add(name)
        return match[1] + data["files"][name]

    pattern = (r"^(agentport @ " + re.escape(f"{URL}/releases/download/v{version}/")
               + r"([^/ ]+\.whl) ;[^\n]+\n    --hash=sha256:)[a-f0-9]{64}$")
    result[requirements] = re.sub(pattern, pin, result[requirements], flags=re.M)
    require(found == expected and result[requirements].count("--hash=sha256:") == len(expected)
            and result[project].count(f'Version="[{version}]"') == 1, "Incomplete SDK pins")
    return result


def pins(write=False):
    proof = (OUT / "proofs" / MANIFEST).read_bytes()
    files = {name: (ROOT / name).read_text(encoding="utf-8") for name in PINS}
    expected = pin_text(files, proof)
    if write:
        for name, text in expected.items():
            (ROOT / name).write_text(text, encoding="utf-8", newline="\n")
    else:
        require(expected == files, "Pins differ from signed release")
    run("node", "--test", "scripts/get_sdk.test.mjs", "scripts/verify_release.test.mjs",
        env={**os.environ, "AGENTPORT_TEST_FIXTURES": str(OUT)})
    return json.loads(proof)["source"]


def review_files(write=False):
    if not IS_RC:
        return pins(write=write)
    source = rc.bind(OUT, write=write)
    run("node", "--test", "scripts/verify_release.test.mjs")
    return source


def verify_files(root, *, full=False):
    args = [] if full else ["--packages"]
    run("node", "scripts/verify_release.mjs", "--out", root, *args)
    openssl = shutil.which("openssl") or Path(os.environ.get("ProgramFiles", "")) / "Git/usr/bin/openssl.exe"
    run(openssl, "dgst", "-sha256", "-verify", "keys/agentport-v1.pub",
        "-signature", root / "proofs/agentport-release.sig", root / "proofs" / MANIFEST)
    run(sys.executable, "sdks/verify_install.py", "--agent", root / "packages")
    run(sys.executable, "scripts/check_live.py", "--offline", "--packages", root / "packages")


def inventory(root):
    paths = {root / name for name in package_names()} | {root / "proofs" / name for name in PROOFS}
    require(len(paths) == 16, "Unexpected inventory")
    return {p.name: (p, digest(p)) for p in paths}


def remote_assets(info, revision, draft, files):
    require(info["tag_name"] == TAG and info["target_commitish"] == revision
            and type(draft) is bool and info["draft"] is draft and info["prerelease"] is IS_RC
            and (not info["published_at"] if draft else info["published_at"] and info["immutable"] is True),
            "Unexpected draft or release state")
    assets = info["assets"]
    require(len(assets) == len(files) and {a["name"] for a in assets} == files.keys(),
            "GitHub release inventory differs")
    for item in assets:
        path, sha = files[item["name"]]
        require(item["state"] == "uploaded" and item["size"] == path.stat().st_size
                and item["digest"] == "sha256:" + sha, "GitHub release bytes differ")


def release_info():
    number = run_id(output("gh", "release", "view", TAG, "--repo", REPO,
                           "--json", "databaseId", "--jq", ".databaseId"))
    return api(f"releases/{number}")


def download_release(revision, *, draft):
    files = inventory(OUT)
    if draft:
        info = release_info()
    else:
        with urllib.request.urlopen(f"https://api.github.com/repos/{REPO}/releases/tags/{TAG}",
                                    timeout=60) as response:
            info = json.load(response)
    remote_assets(info, revision, draft, files)
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        if draft:
            run("gh", "release", "download", TAG, "--repo", REPO, "--dir", folder)
        for name, (path, sha) in files.items():
            target = root / path.parent.name / name
            target.parent.mkdir(exist_ok=True)
            if draft:
                (root / name).rename(target)
            else:
                with urllib.request.urlopen(f"{URL}/releases/download/{TAG}/{name}", timeout=90) as response:
                    target.write_bytes(response.read(path.stat().st_size + 1))
            require(digest(target) == sha, f"Download failed verification for {name}")
        verify_files(root)
    print("PASS 16 downloaded assets, signature and installed consumers")


def check_checkout():
    require(git("remote", "get-url", "origin") in (URL, URL + ".git", f"git@github.com:{REPO}.git"),
            "Unexpected origin")
    require(not git("status", "--porcelain"), "Use a clean release checkout")
    require(not os.environ.get("GH_HOST") or os.environ["GH_HOST"] == "github.com", "Unexpected GitHub host")
    require(output("gh", "api", "user", "--jq", ".login") == OWNER, "Owner GH login required")
    require(all(shutil.which(x) for x in ("node", "npm", "dotnet", "pwsh", "gitleaks")),
            "Missing release prerequisites. See docs/RELEASE.md")


def check_source(source):
    require(api("commits/main")["sha"] == source, "The reviewed main revision changed")
    require(not git("ls-remote", "--tags", "origin", f"refs/tags/{TAG}"), "Version tag already exists")


def draft(args):
    packages.validate_source_versions()
    check_checkout()
    source = git("rev-parse", "HEAD")
    check_source(source)
    require(os.name == "nt" and args.notes.is_file() and args.notes.stat().st_size,
            "Draft requires Windows signing identity and reviewed release notes")
    require(not OUT.exists(), "Use a fresh dedicated checkout with no out directory")
    require(shutil.which("openssl") or (Path(os.environ["ProgramFiles"]) / "Git/usr/bin/openssl.exe").is_file(),
            "OpenSSL required")
    run("gitleaks", "git", "--redact", "--log-opts=--all", ".")
    run("cargo", "audit", "--file", "core/Cargo.lock")
    number = args.run or dispatch("release", "main", approved_commit=source, reuse_run=args.reuse_run)
    wait_for(number, "release", "main", source)
    download(number, OUT, source=source)
    with (OUT / "actions.log").open("xb") as log:
        run("gh", "run", "view", str(number), "--repo", REPO, "--log", stdout=log)
    run("gitleaks", "dir", "--redact", "--max-archive-depth", "2", OUT)
    run(shutil.which("npm"), "--prefix", "sdks/typescript", "ci", "--ignore-scripts")
    run(sys.executable, "sdks/package_release.py", "--verify-only")
    check_source(source)
    run("pwsh", "-NoProfile", "-NonInteractive", "-File", "scripts/sign_release.ps1", "-SourceCommit", source)
    verify_files(OUT, full=True)
    git("switch", "-c", BRANCH)
    require(review_files(write=True) == source, "Manifest source mismatch")
    changes = (rc.DESCRIPTOR,) if IS_RC else PINS
    git("add", "--", *changes)
    git("diff", "--cached", "--check")
    git("commit", "-m", f"Bind signed {TAG} candidate" if IS_RC else f"Pin signed {TAG} downloads")
    revision = git("rev-parse", "HEAD")
    if IS_RC:
        rc.check_revision(revision, source)
    git("push", "origin", f"HEAD:refs/heads/{BRANCH}")
    verify_run = dispatch("verify", BRANCH)
    (OUT / "draft.json").write_text(json.dumps({"revision": revision, "verify_run": verify_run}),
                                    encoding="utf-8")
    run("gh", "release", "create", TAG, "--repo", REPO, "--draft", "--target", revision,
        "--title", f"AgentPort {VERSION}", "--notes-file", args.notes,
        *(("--prerelease", "--latest=false") if IS_RC else ()),
        *(path for path, _ in inventory(OUT).values()))
    download_release(revision, draft=True)
    wait_for(verify_run, "verify", BRANCH, revision)
    print(f"Draft verified. Package run {number}. Review verification {verify_run}. Revision {revision}.")


def tag_exists(revision):
    ref = f"refs/tags/{TAG}"
    lines = git("ls-remote", "--tags", "origin", ref, ref + "^{}").splitlines()
    if not lines:
        return False
    require(f"{revision}\t{ref}^{{}}" in lines, "Remote annotated tag mismatch")
    return True


def push_tag(revision):
    if tag_exists(revision):
        return
    local = git("tag", "--list", TAG)
    if local:
        require(git("cat-file", "-t", f"refs/tags/{TAG}") == "tag"
                and git("rev-parse", f"refs/tags/{TAG}^{{}}") == revision, "Local tag mismatch")
    else:
        git("tag", "-a", TAG, revision, "-m", f"AgentPort {VERSION}")
    git("push", "origin", f"refs/tags/{TAG}")
    require(tag_exists(revision), "Remote tag missing after push")


def finish_publication(revision, source, record):
    info = release_info()
    remote_assets(info, revision, info["draft"], inventory(OUT))
    if info["draft"]:
        require(api("commits/main")["sha"] == source, "The reviewed main revision changed")
        build = json.loads((OUT / "build.json").read_bytes())
        candidate(build["run"], source)
        wait_for(run_id(record["verify_run"]), "verify", BRANCH, revision)
        download_release(revision, draft=True)
        require(api("commits/main")["sha"] == source, "The reviewed main revision changed")
        push_tag(revision)
        run("gh", "release", "edit", TAG, "--repo", REPO,
            "--draft=false", *(("--prerelease", "--latest=false") if IS_RC else ("--prerelease=false", "--latest")))
    else:
        require(tag_exists(revision), "Published tag missing")
    # Keep a dispatch receipt across interrupted public downloads and PR creation.
    workflow = "candidate" if IS_RC else "quickstart"
    receipt = OUT / f"{workflow}.json"
    if receipt.exists():
        number = run_id(json.loads(receipt.read_bytes())["run"])
    else:
        number = dispatch(workflow, TAG)
        receipt.write_text(json.dumps({"run": number}), encoding="utf-8")
    download_release(revision, draft=False)
    wait_for(number, workflow, TAG, revision)
    if IS_RC:
        print(f"PASS prerelease {TAG}. Stable pins unchanged. Candidate installations {number}.")
        return
    existing = api(f"pulls?state=all&base=main&head={OWNER}:{BRANCH}")
    if existing:
        require(any(pr["head"]["sha"] == revision and (pr["state"] == "open" or pr["merged_at"])
                    for pr in existing), "Review existing pins PR before retrying")
        print("Verified existing pins PR")
        return
    run("gh", "pr", "create", "--repo", REPO, "--base", "main", "--head", BRANCH,
        "--title", f"Publish signed {TAG} downloads",
        "--body", f"Verified all 16 release assets. [Public installation checks]({URL}/actions/runs/{number}).")


def publish(args):
    check_checkout()
    revision = git("rev-parse", "HEAD")
    require(git("branch", "--show-current") == BRANCH and revision == args.approve_publication,
            "Review the exact release commit before publication")
    run("node", "scripts/verify_release.mjs")
    source = review_files()
    if IS_RC:
        rc.check_revision(revision, source)
    else:
        require(git("rev-parse", "HEAD^") == source
                and set(git("diff", "--name-only", source, revision).splitlines()) <= set(PINS),
                "Pin branch changed")
    require(api(f"commits/{BRANCH}")["sha"] == revision, "Review branch changed")
    record = json.loads((OUT / "draft.json").read_bytes())
    require(record["revision"] == revision, "Draft revision mismatch")
    finish_publication(revision, source, record)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="action")
    modes.add_parser("plan", help="Show the local plan without changing anything")
    modes.add_parser("verify-local", help="Verify existing signed packages without GitHub or account access")
    build = modes.add_parser("draft", help="Build, sign, pin, upload and verify an unpublished draft")
    build.add_argument("--approve-artifacts", required=True, action="store_true",
                       help="Authorize public build artifacts, the review branch and draft")
    build.add_argument("--notes", type=Path, required=True)
    reuse = build.add_mutually_exclusive_group()
    reuse.add_argument("--reuse-run", type=run_id, help="Reuse unchanged native inputs")
    reuse.add_argument("--run", type=run_id, help="Resume a completed Release for this main SHA")
    release = modes.add_parser("publish", help="Publish the verified draft and check public installations")
    release.add_argument("--approve-publication", required=True, metavar="REVIEW_COMMIT")
    args = parser.parse_args(argv)
    if args.action == "draft":
        args.notes = args.notes.resolve()
        draft(args)
    elif args.action == "publish":
        publish(args)
    elif args.action == "verify-local":
        verify_files(OUT, full=True)
        source = review_files()
        if IS_RC:
            rc.check_revision(git("rev-parse", "HEAD"), source)
        print("PASS candidate descriptor for" if IS_RC else "PASS download pins for", source)
    else:
        print(f"{TAG} at {git('rev-parse', 'HEAD')}. Plan only, no uploads or signing.")
        print("Release on main -> native + SDK checks -> package -> four installations")
        if IS_RC:
            print("Local Windows signature -> candidate descriptor -> verified prerelease draft")
            print("Explicit publication -> four public candidate installations. No latest promotion or stable pin PR.")
        else:
            print("Local Windows signature -> pins -> verified draft -> explicit publication -> public checks -> PR")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError, IndexError) as error:
        sys.exit(f"STOP {error}")
