"""Build a platform wheel containing an explicit release core (no downloads)."""

import argparse
import base64
import csv
import hashlib
import io
from pathlib import Path
import zipfile

ROOT = Path(__file__).resolve().parent
TARGETS = (
    "win_amd64",
    "macosx_11_0_arm64",
    "manylinux_2_35_x86_64",
    "manylinux_2_35_aarch64",
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--target", required=True, choices=TARGETS)
    parser.add_argument("--notices", type=Path)
    args = parser.parse_args()
    binary = args.binary.read_bytes()
    if not binary:
        parser.error("core binary is empty")
    info = "agentport-0.2.0.dist-info"
    suffix = ".exe" if args.target == "win_amd64" else ""
    metadata = (
        "Metadata-Version: 2.4\nName: agentport\nVersion: 0.2.0\n"
        "Requires-Python: >=3.10\nSummary: Local AgentPort client\n"
        "License-Expression: MIT\nLicense-File: LICENSE\n"
    )
    if args.notices:
        metadata += "License-File: THIRD_PARTY_NOTICES.md\n"
    files = {
        "agentport/__init__.py": (ROOT / "agentport/__init__.py").read_bytes(),
        "agentport/bin/agentport-core" + suffix: binary,
        info + "/METADATA": metadata.encode(),
        info + "/licenses/LICENSE": (ROOT / "LICENSE").read_bytes(),
        info + "/WHEEL": (
            "Wheel-Version: 1.0\nGenerator: agentport\nRoot-Is-Purelib: false\n"
            f"Tag: py3-none-{args.target}\n"
        ).encode(),
    }
    if args.notices:
        files[info + "/licenses/THIRD_PARTY_NOTICES.md"] = args.notices.read_bytes()
    record = io.StringIO(newline="")
    writer = csv.writer(record, lineterminator="\n")
    for name, data in files.items():
        digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=")
        writer.writerow([name, "sha256=" + digest.decode(), len(data)])
    writer.writerow([info + "/RECORD", "", ""])
    files[info + "/RECORD"] = record.getvalue().encode()
    args.output.mkdir(parents=True, exist_ok=True)
    wheel = args.output / f"agentport-0.2.0-py3-none-{args.target}.whl"
    with zipfile.ZipFile(wheel, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, data in files.items():
            entry = zipfile.ZipInfo(name)
            entry.create_system = 3
            entry.external_attr = (0o100755 if "/bin/" in name else 0o100644) << 16
            archive.writestr(entry, data, compress_type=zipfile.ZIP_DEFLATED)


if __name__ == "__main__":
    main()
