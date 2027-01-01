"""Offline release orchestration tests. No GitHub writes, real keys or accounts."""
import argparse
import contextlib
import hashlib
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import release_ci as ci
import release as controller


SHA = "1" * 40
OTHER = "2" * 40


def workflow(**changes):
    base = dict(id=45, event="workflow_dispatch", head_sha=SHA, head_branch="main",
                actor={"login": ci.OWNER}, triggering_actor={"login": ci.OWNER},
                status="completed", conclusion="success", path=".github/workflows/release.yml",
                head_repository={"full_name": ci.REPO}, repository={"full_name": ci.REPO})
    return {**base, **changes}


def candidate_blob(extra=None):
    raw = io.BytesIO()
    with zipfile.ZipFile(raw, "w") as archive:
        archive.writestr("build.json", json.dumps(dict(source=SHA, run=45,
                                                     version=ci.packages.VER, nativeRun=45)))
        for file in ci.core_names() | ci.package_names():
            archive.writestr(file, b"fixture")
        if extra:
            archive.writestr(extra, b"unreviewed")
    return raw.getvalue()


def artifact(blob, **changes):
    asset = dict(id=78, name="candidate", workflow_run=dict(id=45, head_sha=SHA), expired=False,
                 digest="sha256:" + hashlib.sha256(blob).hexdigest(), size_in_bytes=len(blob))
    return {**asset, **changes}


class TrustTests(unittest.TestCase):
    def test_only_successful_owner_dispatch_on_main(self):
        self.assertEqual(ci.trusted_run(workflow(), 45, SHA), SHA)
        for override in (dict(id=46), dict(head_sha=OTHER), dict(head_branch="dev"),
                         dict(event="pull_request"), dict(status="in_progress"),
                         dict(conclusion="failure"), dict(path=".github/workflows/verify.yml"),
                         dict(actor={"login": "guest"}), dict(triggering_actor={"login": "guest"}),
                         dict(head_repository={"full_name": "other/repo"}),
                         dict(repository={"full_name": "other/repo"})):
            with self.subTest(override=override), self.assertRaises(ValueError):
                ci.trusted_run(workflow(**override), 45, SHA)

    def test_artifact_requires_unique_live_source_and_digest(self):
        good = artifact(b"data")
        for bad in ([], [good, good], [artifact(b"x", expired=True)],
                    [artifact(b"x", workflow_run=dict(id=49, head_sha=SHA))],
                    [artifact(b"x", workflow_run=dict(id=45, head_sha=OTHER))],
                    [artifact(b"x", digest=None)], [artifact(b"x", size_in_bytes=0)]):
            with patch.object(ci, "api", side_effect=[workflow(), {"artifacts": bad}]), \
                    self.assertRaises(ValueError):
                ci.candidate(45)

    def test_fresh_and_reused_candidate_extract_only_expected_files(self):
        blob = candidate_blob()
        for reuse in (True, False):
            with tempfile.TemporaryDirectory() as tmp, patch.object(ci.packages, "validate_cores") as validate:
                root = Path(tmp)
                record = ci.unpack(blob, artifact(blob), SHA, root, cores_only=reuse)
                self.assertEqual(record["nativeRun"], 45)
                self.assertEqual(len([p for p in root.rglob("*") if p.is_file()]), 4 if reuse else 19)
                validate.assert_called_once_with(root / "cores")
                with self.assertRaises(FileExistsError):
                    ci.unpack(blob, artifact(blob), SHA, root, cores_only=reuse)

    def test_zip_digest_path_and_source_checked_before_writing(self):
        blob = candidate_blob()
        outside = candidate_blob("../escape")
        for raw, asset, source in ((blob + b"x", artifact(blob), SHA),
                                   (blob, artifact(blob, digest="sha256:" + "0" * 64), SHA),
                                   (blob, artifact(blob), OTHER), (outside, artifact(outside), SHA)):
            with tempfile.TemporaryDirectory() as tmp:
                with self.assertRaises(ValueError):
                    ci.unpack(raw, asset, source, Path(tmp) / "bundle")
                self.assertEqual(list(Path(tmp).iterdir()), [])

    def test_native_changes_or_missing_history_reject_reuse(self):
        with patch.object(ci, "git", side_effect=["", "core/Cargo.lock"]) as git, self.assertRaises(ValueError):
            ci.same_native_inputs(SHA)
        self.assertIn("rust-toolchain*", git.call_args.args)
        self.assertIn(".cargo", git.call_args.args)
        self.assertIn(".github/workflows/native.yml", git.call_args.args)
        with patch.object(ci, "git", side_effect=ValueError("not ancestor")), self.assertRaises(ValueError):
            ci.same_native_inputs(SHA)

    def test_public_matrix_reuse_requires_the_identical_tagged_tree(self):
        quick = workflow(path=".github/workflows/quickstart.yml", head_branch="v1.2.3",
                         head_commit={"tree_id": OTHER})
        self.assertTrue(ci.public_installation_checked(SHA, OTHER, "v1.2.3", [quick]))
        for changes in (dict(head_branch="main"), dict(head_sha=OTHER), dict(event="pull_request"),
                        dict(conclusion="failure"), dict(head_commit={"tree_id": SHA}),
                        dict(head_repository={"full_name": "fork/repo"})):
            self.assertFalse(ci.public_installation_checked(SHA, OTHER, "v1.2.3", [{**quick, **changes}]))

    @patch.object(ci.packages, "VER", "1.2.3")
    @patch.object(controller, "TAG", "v1.2.3")
    def test_changed_tree_fallback_and_immutable_release_proof(self):
        quick = workflow(path=".github/workflows/quickstart.yml", head_branch=controller.TAG,
                         head_commit={"tree_id": OTHER})
        for immutable, answer in ((False, "false"), (True, "true")):
            with tempfile.TemporaryDirectory() as tmp:
                out = Path(tmp) / "output"
                env = {"GITHUB_OUTPUT": str(out), "GITHUB_REPOSITORY": ci.REPO, "PR_HEAD": SHA}
                released = dict(immutable=immutable, draft=False, prerelease=False, target_commitish=SHA)
                with patch.dict(ci.os.environ, env), patch.object(ci, "git", return_value=OTHER), \
                        patch.object(ci, "api", side_effect=[dict(workflow_runs=[quick]), released]):
                    ci.quickstart()
                self.assertEqual(out.read_text().strip(), "checked=" + answer)


class CoordinatorTests(unittest.TestCase):
    def test_plan_never_publishes_and_approval_is_explicit(self):
        with patch.object(controller, "git", return_value=SHA), patch.object(controller, "draft") as draft, \
                patch.object(controller, "publish") as publish, contextlib.redirect_stdout(io.StringIO()), \
                contextlib.redirect_stderr(io.StringIO()):
            controller.main([])
            for argv in (["draft", "--notes", "notes.md"], ["publish"],
                         ["draft", "--approve-artifacts", "--notes", "x", "--run", "1", "--reuse-run", "2"]):
                with self.assertRaises(SystemExit):
                    controller.main(argv)
            draft.assert_not_called()
            publish.assert_not_called()

    def test_dispatch_is_bound_to_the_approved_commit(self):
        link = controller.URL + "/actions/runs/123"
        with patch.object(controller, "output", return_value=link) as output, contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(controller.dispatch("release", "main", approved_commit=SHA, reuse_run=45), 123)
            self.assertIn("approved_commit=" + SHA, output.call_args.args)
            self.assertIn("reuse_run=45", output.call_args.args)
        with patch.object(controller, "output", return_value="unknown"), self.assertRaises(ValueError):
            controller.dispatch("release", "main")

    def test_draft_rechecks_source_before_signing_and_never_publishes(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(controller, "check_checkout"), \
                patch.object(controller, "git", return_value=SHA), \
                patch.object(controller, "check_source", side_effect=[None, ValueError("main changed")]), \
                patch.object(controller, "OUT", Path(tmp) / "out"), patch.object(controller, "run") as run, \
                patch.object(controller, "download", side_effect=lambda *a, **k: controller.OUT.mkdir()), \
                patch.object(controller, "wait_for"), \
                patch.object(controller.shutil, "which", return_value="executable"), \
                patch.object(controller.os, "name", "nt"), self.assertRaisesRegex(ValueError, "main changed"):
            args = argparse.Namespace(run=45, notes=ROOT / "CHANGELOG.md")
            controller.draft(args)
        self.assertNotIn("sign_release.ps1", str(run.call_args_list))
        self.assertNotIn("release', 'edit", str(run.call_args_list))

    @patch.object(controller, "IS_RC", False)
    def test_draft_runs_only_offline_checks_before_publication(self):
        def fake_git(*args):
            if args[0] == "rev-parse":
                return SHA
            return ""

        with tempfile.TemporaryDirectory() as tmp, patch.object(controller, "check_checkout"), \
                patch.object(controller, "git", side_effect=fake_git), patch.object(controller, "check_source"), \
                patch.object(controller, "OUT", Path(tmp) / "out"), patch.object(controller, "run") as run, \
                patch.object(controller, "download", side_effect=lambda *a, **k: controller.OUT.mkdir()), \
                patch.object(controller, "wait_for") as wait, patch.object(controller, "pins", return_value=SHA), \
                patch.object(controller, "download_release") as check, patch.object(controller, "inventory", return_value={}), \
                patch.object(controller, "dispatch", side_effect=[45, 67]) as start, \
                patch.object(controller.shutil, "which", return_value="executable"), \
                patch.object(controller.os, "name", "nt"), contextlib.redirect_stdout(io.StringIO()):
            controller.draft(argparse.Namespace(run=None, reuse_run=34, notes=ROOT / "CHANGELOG.md"))
            self.assertEqual([x.args[0] for x in start.call_args_list], ["release", "verify"])
            self.assertEqual(start.call_args_list[0].kwargs["reuse_run"], 34)
            self.assertEqual([x.args[0] for x in wait.call_args_list], [45, 67])
            check.assert_called_once_with(SHA, draft=True)
            commands = [x.args for x in run.call_args_list]
            self.assertIn((sys.executable, "scripts/check_live.py", "--offline", "--packages",
                           controller.OUT / "packages"), commands)
            self.assertEqual(len([c for c in commands if "--draft" in c]), 1)
            self.assertFalse(any("--draft=false" in c or "--inference" in c or "--connect" in c for c in commands))
            self.assertEqual(json.loads((controller.OUT / "draft.json").read_bytes())["verify_run"], 67)

    @patch.multiple(ci.packages, VER="1.2.3", PY_VER="1.2.3")
    @patch.object(controller, "VERSION", "1.2.3")
    def test_signed_pins_cover_all_platforms_and_are_idempotent(self):
        old = {name: (ROOT / name).read_text(encoding="utf-8") for name in controller.PINS}
        proof = json.dumps(dict(version=ci.packages.VER, source=SHA,
                           files={ci.packages.wheel(rid): str(i) * 64 for i, rid in enumerate(ci.TARGETS)})).encode()
        previous = {k: v.replace("0.8.1", "0.0.1") for k, v in old.items()}
        pins = controller.pin_text(previous, proof)
        self.assertTrue(all("0.0.1" not in text for text in pins.values()))
        self.assertEqual(pins, controller.pin_text(pins, proof))
        self.assertIn(hashlib.sha256(proof).hexdigest(), pins["scripts/get_sdk.mjs"])
        for i in range(4):
            self.assertIn("sha256:" + str(i) * 64, pins["examples/requirements.txt"])
        old["examples/requirements.txt"] = old["examples/requirements.txt"].replace("https://", "http://", 1)
        with self.assertRaises(ValueError):
            controller.pin_text(old, proof)

    def test_tag_resume_never_replaces_mismatched_or_lightweight_tags(self):
        ref = f"refs/tags/{controller.TAG}"
        with patch.object(controller, "git", return_value=f"{SHA}\t{ref}^{{}}") as git:
            controller.push_tag(SHA)
            git.assert_called_once()
        for line in (f"{OTHER}\t{ref}^{{}}", f"{SHA}\t{ref}"):
            with patch.object(controller, "git", return_value=line) as git, self.assertRaises(ValueError):
                controller.push_tag(SHA)
            git.assert_called_once()

    @patch.object(controller, "IS_RC", False)
    def test_resume_after_tag_push_and_after_publication(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(controller, "OUT", Path(tmp)), \
                patch.object(controller, "inventory", return_value={}), \
                patch.object(controller, "remote_assets"), patch.object(controller, "wait_for"), \
                patch.object(controller, "candidate"), patch.object(controller, "tag_exists", return_value=True), \
                patch.object(controller, "release_info", side_effect=[{"draft": True}, {"draft": False}]), \
                patch.object(controller, "download_release", side_effect=[None, OSError("interrupted"), None]), \
                patch.object(controller, "api", side_effect=[{"sha": OTHER}, {"sha": OTHER}, []]), \
                patch.object(controller, "dispatch", return_value=42) as start, \
                patch.object(controller, "run") as command, patch.object(controller, "git") as git:
            (Path(tmp) / "build.json").write_text('{"run": 45}')
            with self.assertRaises(OSError):
                controller.finish_publication(SHA, OTHER, {"verify_run": 41})
            controller.finish_publication(SHA, OTHER, {"verify_run": 41})
            start.assert_called_once_with("quickstart", controller.TAG)
            git.assert_not_called()
            self.assertEqual([x.args[:3] for x in command.call_args_list],
                             [("gh", "release", "edit"), ("gh", "pr", "create")])

    def test_public_tag_mismatch_stops_before_any_write(self):
        with patch.object(controller, "release_info", return_value={"draft": False}), \
                patch.object(controller, "remote_assets"), patch.object(controller, "inventory"), \
                patch.object(controller, "tag_exists", return_value=False), \
                patch.object(controller, "run") as run, patch.object(controller, "dispatch") as dispatch, \
                self.assertRaises(ValueError):
            controller.finish_publication(SHA, OTHER, {})
        run.assert_not_called()
        dispatch.assert_not_called()

    def test_remote_inventory_rejects_mismatches(self):
        with tempfile.TemporaryDirectory() as tmp:
            file = Path(tmp) / "package"
            file.write_bytes(b"fixture")
            sha = controller.digest(file)
            files = {file.name: (file, sha)}
            item = dict(name=file.name, size=7, state="uploaded", digest="sha256:" + sha)
            info = dict(target_commitish=SHA, tag_name=controller.TAG, draft=True,
                        prerelease=controller.IS_RC, published_at=None, assets=[item])
            controller.remote_assets(info, SHA, True, files)
            for bad in (dict(prerelease=not controller.IS_RC), dict(assets=[item, item]), dict(assets=[dict(item, size=8)]),
                        dict(assets=[dict(item, digest="other")]), dict(draft=False), dict(target_commitish=OTHER)):
                with self.assertRaises(ValueError):
                    controller.remote_assets({**info, **bad}, SHA, True, files)
