"""Rehearse a 0.8.1 profile upgrade with temporary copies of two Rust test crates."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BASE = "3359c9366894f3cc478c7f761216268091bcf39a"
TEST = "engine::tests::agent::previous_storage_roundtrip"


def append(target, text):
    with target.open("a", encoding="utf-8") as file:
        file.write("\n" + text + "\n")


def prepare(root, previous):
    if previous:
        archive = root / "baseline.zip"
        subprocess.run(["git", "archive", "--format=zip", "-o", archive, BASE, "core"],
                       check=True, cwd=ROOT)
        with zipfile.ZipFile(archive) as source:
            source.extractall(root)
    else:
        paths = subprocess.check_output(["git", "ls-files", "-z", "--", "core"], cwd=ROOT)
        for raw in paths.split(b"\0"):
            if raw:
                path = Path(os.fsdecode(raw))
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / path, root / path)
    src = root / "core/src"
    # Inject only test helpers into temporary trees. Never provide a path to a real profile.
    append(src / "auth/vault.rs", (ROOT / "scripts/upgrade/profile.rs").read_text(encoding="utf-8"))
    append(src / "auth.rs", "#[cfg(test)] pub(crate) use vault::upgrade_profile;")
    append(src / "engine/tests/agent.rs", (ROOT / "scripts/upgrade/roundtrip.rs").read_text(encoding="utf-8"))
    append(src / "engine/tests/agent.rs", f"const PREVIOUS_SOURCE: bool = {str(previous).lower()};")
    if not previous:
        append(src / "engine/tests/agent.rs", (ROOT / "scripts/upgrade/sessions.rs").read_text(encoding="utf-8"))
    else:
        append(src / "engine/tests/agent.rs", """
async fn new_namespace(_: &mut Engine, _: &Peer<'_>, phase: &str) {
    assert_eq!(phase, "previous");
}
""")


def main():
    with tempfile.TemporaryDirectory(prefix="agentport-upgrade-") as directory:
        root = Path(directory).resolve()
        old, new, profile = (root / name for name in ("previous", "current", "profile"))
        for path in (old, new, profile):
            path.mkdir()
        prepare(old, True)
        prepare(new, False)
        for source, phase in [(old, "create"), (new, "upgrade"), (old, "previous"), (new, "reopen")]:
            result = subprocess.run(
                ["cargo", "test", "--offline", "--release", "--locked", "--bin", "agentport-core",
                 TEST, "--", "--exact", "--nocapture"], cwd=source / "core", check=True, timeout=900,
                # Never reuse the checkout's test executable or leave injected tests in its cache.
                env={**os.environ, "AGENTPORT_UPGRADE_DIR": str(profile), "AGENTPORT_PHASE": phase,
                     "CARGO_TARGET_DIR": str(source / "target"), "CARGO_BUILD_BUILD_DIR": str(source / "build")},
                stdout=subprocess.PIPE, text=True, encoding="utf-8", errors="replace")
            print(result.stdout, flush=True)
            if "1 passed; 0 failed" not in result.stdout:
                raise RuntimeError(f"Upgrade test did not run in {phase}")
            print(f"PASS {phase}", flush=True)


if __name__ == "__main__":
    main()
