"""Offline release-candidate checks with no real keys, dispatches or uploads."""
import argparse
import contextlib
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import release as controller
import release_ci as ci
import verify_candidate as rc


SOURCE = "1" * 40
REVISION = "2" * 40
VERSION = "1.0.0-rc.1"
TAG = "v" + VERSION
BRANCH = "release/" + VERSION + "-candidate"


class CandidateTests(unittest.TestCase):
    def setUp(self):
        stack = contextlib.ExitStack()
        self.addCleanup(stack.close)
        for obj, values in ((ci.packages, dict(VER=VERSION, PY_VER="1.0.0rc1")),
                            (controller, dict(VERSION=VERSION, TAG=TAG, BRANCH=BRANCH, IS_RC=True))):
            stack.enter_context(patch.multiple(obj, **values))
        self.temp = Path(stack.enter_context(tempfile.TemporaryDirectory()))
        self.out = self.temp / "out"
        stack.enter_context(patch.object(controller, "OUT", self.out))
        stack.enter_context(patch.object(rc, "ROOT", self.temp))
        self.manifest = json.dumps(dict(project="AgentPort", schema=1, version=VERSION,
                                        source=SOURCE)).encode()

    def create_proof(self):
        (self.out / "proofs").mkdir(parents=True)
        (self.out / "proofs/agentport-release.json").write_bytes(self.manifest)

    def test_candidate_binding_is_canonical_and_cannot_rewrite_stable_pins(self):
        self.create_proof()
        with patch.object(controller, "pins", side_effect=AssertionError("stable pin mutation")):
            self.assertEqual(controller.review_files(write=True), SOURCE)
            self.assertEqual(controller.review_files(), SOURCE)
        path = self.temp / rc.DESCRIPTOR
        record = json.loads(path.read_bytes())
        self.assertEqual(record, dict(channel="rc", project="AgentPort", schema=1, source=SOURCE,
                                      version=VERSION, manifestSha256=hashlib.sha256(self.manifest).hexdigest()))
        with self.assertRaises((ValueError, FileExistsError)):
            rc.bind(self.out, write=True)
        original = path.read_bytes()
        for bad in (dict(source=REVISION), dict(channel="stable"), dict(version="1.0.0"),
                    dict(manifestSha256="a" * 64), dict(asset="outside")):
            path.write_bytes(rc.encode({**record, **bad}))
            with self.assertRaises(ValueError):
                rc.bind(self.out)
        path.write_bytes(original)
        (self.out / "proofs/agentport-release.json").write_bytes(self.manifest + b"\n")
        with self.assertRaises(ValueError):
            rc.bind(self.out)
        with self.assertRaises(ValueError):
            controller.pin_text({}, self.manifest)

    def test_require_exact_single_parent_and_only_added_regular_descriptor(self):
        triples = [f"{REVISION} {SOURCE}", f"A\t{rc.DESCRIPTOR}", f"100644 blob {'a'*40}\t{rc.DESCRIPTOR}"]
        with patch.object(rc, "git", side_effect=triples):
            rc.check_revision(REVISION, SOURCE)
        for index, value in [(0, REVISION), (0, f"{REVISION} {SOURCE} {SOURCE}"),
                             (0, f"{REVISION} {REVISION}"), (1, "M\t" + rc.DESCRIPTOR),
                             (1, triples[1] + "\nM\tscripts/get_sdk.mjs"), (2, triples[2].replace("100644", "120000"))]:
            bad = triples.copy()
            bad[index] = value
            with self.subTest(value=value), patch.object(rc, "git", side_effect=bad), self.assertRaises(ValueError):
                rc.check_revision(REVISION, SOURCE)

    def test_refuse_stable_or_unknown_channel_before_any_download(self):
        for version in ("1.0.0", "1.0.0-alpha.1", "1.0.0-rc.0", "0.8.1"):
            with patch.object(ci.packages, "VER", version), patch.object(rc, "fetch") as fetch, \
                    self.assertRaises(ValueError):
                rc.public(self.out)
            fetch.assert_not_called()

    def test_remote_channel_and_inventory_must_match(self):
        path = self.temp / "package"
        path.write_bytes(b"fixture")
        digest = controller.digest(path)
        files = {path.name: (path, digest)}
        asset = dict(name=path.name, size=7, state="uploaded", digest="sha256:" + digest)
        for draft in (True, False):
            record = dict(tag_name=TAG, target_commitish=REVISION, draft=draft, prerelease=True,
                          published_at=None if draft else "date", immutable=not draft, assets=[asset])
            controller.remote_assets(record, REVISION, draft, files)
            for change in (dict(prerelease=False), dict(target_commitish=SOURCE), dict(tag_name="v1.0.0"),
                           dict(assets=[asset, asset]), dict(assets=[]), dict(draft=not draft)):
                with self.assertRaises(ValueError):
                    controller.remote_assets({**record, **change}, REVISION, draft, files)

    def test_publication_requires_exact_approval_and_never_promotes_or_opens_a_pins_pr(self):
        with patch.object(controller, "check_checkout"), patch.object(controller, "git", side_effect=[REVISION, BRANCH]), \
                patch.object(controller, "run") as command, self.assertRaises(ValueError):
            controller.publish(argparse.Namespace(approve_publication=SOURCE))
        command.assert_not_called()
        self.out.mkdir()
        (self.out / "build.json").write_text('{"run": 11}')
        with patch.object(controller, "inventory", return_value={}), patch.object(controller, "remote_assets"), \
                patch.object(controller, "release_info", side_effect=[dict(draft=True), dict(draft=False)]), \
                patch.object(controller, "api", side_effect=[dict(sha=SOURCE), dict(sha=SOURCE)]) as api, \
                patch.object(controller, "candidate"), patch.object(controller, "wait_for") as wait, \
                patch.object(controller, "download_release", side_effect=[None, OSError("interrupted"), None]), \
                patch.object(controller, "push_tag"), patch.object(controller, "tag_exists", return_value=True), \
                patch.object(controller, "dispatch", return_value=45) as dispatch, patch.object(controller, "run") as command:
            with self.assertRaises(OSError):
                controller.finish_publication(REVISION, SOURCE, {"verify_run": 12})
            controller.finish_publication(REVISION, SOURCE, {"verify_run": 12})
        dispatch.assert_called_once_with("candidate", TAG)
        self.assertEqual(wait.call_args.args, (45, "candidate", TAG, REVISION))
        self.assertEqual(api.call_count, 2)
        command.assert_called_once_with("gh", "release", "edit", TAG, "--repo", ci.REPO,
                                        "--draft=false", "--prerelease", "--latest=false")

    def test_verified_candidate_never_skips_stable_quickstart(self):
        with patch.dict(ci.os.environ, GITHUB_REPOSITORY=ci.REPO, PR_HEAD=REVISION,
                        GITHUB_OUTPUT=str(self.temp / "result")), patch.object(ci, "api") as api:
            ci.quickstart()
        api.assert_not_called()
        self.assertEqual((self.temp / "result").read_text().strip(), "checked=false")


    def test_candidate_draft_only_stages_the_descriptor_and_uses_prerelease_flags(self):
        def fake_git(*args):
            if args[0] == "rev-parse":
                return REVISION if (self.temp / rc.DESCRIPTOR).exists() else SOURCE
            return ""

        with patch.object(controller, "check_checkout"), patch.object(ci.packages, "validate_source_versions"), \
                patch.object(controller, "git", side_effect=fake_git) as git, patch.object(controller, "check_source"), \
                patch.object(controller, "run") as run, patch.object(controller, "verify_files"), \
                patch.object(controller, "download", side_effect=lambda *a, **k: self.create_proof()), \
                patch.object(controller, "wait_for"), patch.object(controller, "pins") as pins, \
                patch.object(controller, "download_release") as check, patch.object(controller, "inventory", return_value={}), \
                patch.object(controller, "dispatch", side_effect=[45, 67]) as start, \
                patch.object(controller.shutil, "which", return_value="executable"), \
                patch.object(controller.os, "name", "nt"), patch.object(rc, "check_revision") as ancestry, \
                contextlib.redirect_stdout(io.StringIO()):
            controller.draft(argparse.Namespace(run=None, reuse_run=None, notes=ROOT / "CHANGELOG.md"))
        pins.assert_not_called()
        ancestry.assert_called_once_with(REVISION, SOURCE)
        self.assertEqual([x.args for x in git.call_args_list if x.args[0] == "add"],
                         [("add", "--", rc.DESCRIPTOR)])
        self.assertEqual(start.call_args.args, ("verify", BRANCH))
        check.assert_called_once_with(REVISION, draft=True)
        create, = [x.args for x in run.call_args_list if x.args[:3] == ("gh", "release", "create")]
        self.assertIn("--draft", create)
        self.assertIn("--prerelease", create)
        self.assertIn("--latest=false", create)
        self.assertNotIn("--latest", create)
        self.assertEqual(create[create.index("--target") + 1], REVISION)
        self.assertFalse(any("--draft=false" in x.args for x in run.call_args_list))

    def test_public_candidate_needs_an_annotated_tag_and_exact_dispatch(self):
        env = dict(GITHUB_ACTIONS="true", GITHUB_REF="refs/tags/" + TAG, GITHUB_SHA=REVISION,
                   GITHUB_EVENT_NAME="workflow_dispatch", GITHUB_REPOSITORY=ci.REPO)
        with patch.dict(rc.os.environ, env), patch.object(rc, "git", side_effect=[REVISION, "tag", REVISION, ""]):
            self.assertEqual(rc.checkout(), REVISION)
        for settings in (dict(GITHUB_REF="refs/heads/main"), dict(GITHUB_SHA=SOURCE),
                         dict(GITHUB_EVENT_NAME="push"), dict(GITHUB_REPOSITORY="fork/AgentPort")):
            with patch.dict(rc.os.environ, {**env, **settings}), \
                    patch.object(rc, "git", side_effect=[REVISION, "tag", REVISION, ""]), self.assertRaises(ValueError):
                rc.checkout()
        for git_results in ([REVISION, "commit"], [REVISION, "tag", SOURCE], [REVISION, "tag", REVISION, "dirty"]):
            with patch.object(rc, "git", side_effect=git_results), self.assertRaises(ValueError):
                rc.checkout()

    def inventory(self):
        body = b"synthetic"
        assets = [dict(name=Path(name).name, size=len(body), state="uploaded",
                       digest="sha256:" + hashlib.sha256(body).hexdigest(),
                       browser_download_url="https://invalid.invalid/never-used")
                  for name in sorted(ci.package_names() | rc.PROOFS)]
        return dict(tag_name=TAG, target_commitish=REVISION, draft=False, prerelease=True,
                    published_at="date", immutable=True, assets=assets)

    def test_public_download_uses_fixed_paths_and_binds_all_sixteen_assets(self):
        record = self.inventory()
        with patch.object(rc, "fetch", side_effect=[json.dumps(record).encode()] + [b"synthetic"] * 16) as fetch:
            rc.download(self.out, REVISION)
        self.assertEqual({p.relative_to(self.out).as_posix() for p in self.out.rglob("*") if p.is_file()},
                         ci.package_names() | {"proofs/" + n for n in rc.PROOFS})
        self.assertEqual(len(fetch.call_args_list), 17)
        for call in fetch.call_args_list[1:]:
            self.assertTrue(call.args[0].startswith(f"https://github.com/{ci.REPO}/releases/download/{TAG}/"))

    def test_malformed_or_changed_remote_assets_stop_before_execution(self):
        record = self.inventory()
        assets = record["assets"]
        for change in (dict(prerelease=False), dict(target_commitish=SOURCE), dict(tag_name="v1.0.0"),
                       dict(assets=assets[1:]), dict(assets=assets[:-1] + [assets[0]]),
                       dict(assets=[dict(assets[0], name="../escape")] + assets[1:]),
                       dict(assets=[dict(assets[0], size=ci.MAX_ARCHIVE)] + assets[1:]),
                       dict(immutable=False), dict(draft=True)):
            with patch.object(rc, "fetch", return_value=json.dumps({**record, **change}).encode()) as fetch, \
                    self.assertRaises(ValueError):
                rc.download(self.out, REVISION)
            self.assertEqual(fetch.call_count, 1)
            self.assertFalse(self.out.exists())
        with patch.object(rc, "checkout", return_value=REVISION), \
                patch.object(rc, "fetch", side_effect=[json.dumps(record).encode(), b"different"]), \
                patch.object(rc.subprocess, "run") as run, self.assertRaises(ValueError):
            rc.public(self.out)
        run.assert_not_called()

    def test_signature_and_parent_checks_precede_any_installed_consumer(self):
        with patch.object(rc, "checkout", return_value=REVISION), patch.object(rc, "download"), \
                patch.object(rc.subprocess, "run", side_effect=subprocess.CalledProcessError(1, ["node"])) as run, \
                patch.object(ci.packages, "verify") as verify, self.assertRaises(subprocess.CalledProcessError):
            rc.public(self.out)
        verify.assert_not_called()
        self.assertEqual(run.call_count, 1)
        self.assertEqual(run.call_args.args[0][:2], ["node", "scripts/verify_release.mjs"])
        with patch.object(rc, "checkout", return_value=REVISION), patch.object(rc, "download"), \
                patch.object(rc, "verify_packages", return_value=SOURCE), \
                patch.object(rc, "check_revision", side_effect=ValueError("not a direct child")), \
                patch.object(rc.subprocess, "run") as run, self.assertRaises(ValueError):
            rc.public(self.out)
        run.assert_not_called()
