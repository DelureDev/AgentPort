"""Download fixed public 0.8.1 fixtures into temporary storage and run offline QA.

Requires a trusted local build of all three SDKs. No release token, sign-in or
inference is needed. Use check_compat.py directly with existing offline files.
"""
from pathlib import Path
import sys
import tempfile

import check_compat as compat
from verify_candidate import fetch


def main():
    base = f"https://github.com/DelureDev/AgentPort/releases/download/v{compat.LEGACY}/"
    # Never derive a path, URL or size limit from downloaded metadata.
    expected = {"proofs/agentport-release.json": 64 << 10, "proofs/agentport-release.sig": 4096,
                "packages/SHA256SUMS": 32 << 10}
    expected.update({"packages/" + name: 128 << 20 for name in compat.legacy_names(compat.host_rid())})
    with tempfile.TemporaryDirectory(prefix="agentport-previous-") as directory:
        root = Path(directory).resolve()
        for relative, limit in expected.items():
            path = root / relative
            path.parent.mkdir(exist_ok=True)
            data = fetch(base + path.name, limit)
            with path.open("xb") as file:
                file.write(data)
        # Reuse the offline signature, source, file and embedded Core checks.
        compat.check(root, compat.REPO / "out/local")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError):
        sys.exit("STOP public 0.8.1 download or local compatibility check failed")
