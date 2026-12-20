"""Generate third-party notices for the four bundled native release targets.

Uses Cargo's locked default-feature normal dependency trees (including proc macros).
Cargo may download locked sources into its cache; it never compiles or updates the
lockfile. No license texts are fetched separately or inferred from SPDX identifiers.
"""

import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

TARGETS = (
    "x86_64-pc-windows-msvc",
    "aarch64-apple-darwin",
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
)
NOTICE_NAME = re.compile(
    r"^(?:(?:third[._ -]?party[._ -]?)?(?:licen[cs]es?|notices?)|"
    r"unlicense|copying|copyrights?|authors)(?:$|[._-])", re.I
)
TREE_PACKAGE = re.compile(r"^(\S+) v(\S+)(?:\s|$)")


def cargo(manifest, *arguments):
    return subprocess.check_output(
        ["cargo", *arguments, "--manifest-path", str(manifest), "--locked", "--color", "never"],
        text=True, encoding="utf-8",
    )


def dependency_union(manifest):
    """Resolve exact Cargo package records for the normal dependency union."""
    selected = {}
    target_membership = defaultdict(set)
    features = defaultdict(set)
    for target in TARGETS:
        metadata = json.loads(cargo(manifest, "metadata", "--format-version", "1", "--filter-platform", target))
        workspace = set(metadata["workspace_members"])
        candidates = defaultdict(list)
        for package in metadata["packages"]:
            candidates[(package["name"], package["version"])].append(package)
        for node in metadata["resolve"]["nodes"]:
            features[node["id"]].update(node["features"])
        tree = cargo(manifest, "tree", "--edges", "normal", "--target", target, "--prefix", "none", "--format", "{p}")
        for line in tree.splitlines():
            match = TREE_PACKAGE.match(line)
            if not match:
                raise ValueError(f"unrecognized cargo tree output: {line!r}")
            matches = candidates[match.groups()]
            if len(matches) != 1:
                raise ValueError(f"ambiguous or missing Cargo package: {match.group(0)}")
            package = matches[0]
            if package["id"] in workspace:
                continue
            selected[package["id"]] = package
            target_membership[package["id"]].add(target)
    return sorted(selected.values(), key=lambda p: (p["name"], p["version"], p["id"])), target_membership, features


def read_notice(path):
    data = path.read_bytes()
    if b"\x00" in data:
        raise ValueError("binary notice file")
    try:
        text = data.decode("utf-8-sig")
    except UnicodeDecodeError:
        text = data.decode("cp1252")
    text = text.replace("\r\n", "\n").replace("\r", "\n").strip()
    if not text:
        raise ValueError("empty notice file")
    return text


def notice_files(root, declared=None):
    """Collect nested notices too, including crate-bundled third-party sources."""
    paths = set()
    for path in root.rglob("*"):
        if not path.is_file() or path.is_symlink():
            continue
        relative = path.relative_to(root)
        in_license_directory = any(part.lower() in {"licenses", "licences"} for part in relative.parts[:-1])
        if NOTICE_NAME.match(path.name) or path.name.lower().endswith(".license") or in_license_directory:
            paths.add(path)
    if declared:
        path = Path(declared)
        paths.add(path if path.is_absolute() else root / path)
    return sorted(paths, key=lambda p: p.as_posix())


def dbus_headers(root):
    """Retain embedded libdbus library source copyright/license headers.

    This is deliberately limited to the library directory, not GPL-only tools or
    test executables. COPYING is collected independently with both upstream texts.
    """
    library = root / "vendor/dbus/dbus"
    for path in sorted(library.rglob("*")):
        if path.suffix not in {".c", ".h"} or not path.is_file():
            continue
        text = read_notice(path)
        header = re.match(r"\s*(/\*.*?\*/)", text, re.S)
        if header and re.search(r"copyright", header[1], re.I):
            yield path.relative_to(root).as_posix() + " (library source header)", header[1]


def generate(packages, targets, features):
    texts = {}
    origins = defaultdict(set)
    records = []
    missing = []

    def retain(text, owner, source):
        digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
        texts[digest] = text
        origins[digest].add((owner, source))
        return digest

    for package in packages:
        owner = f"{package['name']} {package['version']}"
        root = Path(package["manifest_path"]).parent
        references = set()
        primary = False
        for path in notice_files(root, package.get("license_file")):
            source = path.relative_to(root).as_posix() if path.is_relative_to(root) else path.name
            try:
                text = read_notice(path)
            except (OSError, ValueError, UnicodeError) as error:
                missing.append(f"{owner}: {source}: {type(error).__name__}")
                continue
            references.add(retain(text, owner, source))
            if (re.match(r"^(unlicense|licen[cs]es?|copying)", path.name, re.I)
                    or any(part.lower() in {"licenses", "licences"} for part in (path.relative_to(root).parts[:-1] if path.is_relative_to(root) else ()))
                    or package.get("license_file")):
                primary = True
        if package["name"] == "libdbus-sys" and "vendored" in features[package["id"]]:
            copying = root / "vendor/dbus/COPYING"
            if not copying.is_file():
                missing.append(f"{owner}: missing embedded libdbus vendor/dbus/COPYING")
            for source, text in dbus_headers(root):
                references.add(retain(text, owner, source))
        if not primary:
            missing.append(f"{owner}: no packaged license/COPYING text (SPDX: {package.get('license') or 'undeclared'})")
        records.append((package, references))

    ordered = sorted(texts)
    labels = {digest: f"notice-{index + 1}" for index, digest in enumerate(ordered)}
    lines = ["# Bundled native third-party notices", "", "Generated from locked Cargo sources for the union of normal dependencies on:", ""]
    lines.extend(f"- `{target}`" for target in TARGETS)
    lines += ["", "Default Cargo features are used. Build-only and dev-only dependency edges are excluded;",
              "proc-macro normal dependencies are included conservatively. Nested packaged notices",
              "and embedded vendored libdbus library copyright/license headers are retained.",
              "Identical text is stored once with every originating package/file listed.",
              "SPDX declarations are copied from manifests; alternatives are not selected here.", "",
              "## Missing notice text", ""]
    lines.extend(f"- {item}" for item in missing)
    if not missing:
        lines.append("No missing packaged license texts detected.")
    lines += ["", "## Dependency inventory", ""]
    for package, references in records:
        lines += [f"### {package['name']} {package['version']}", "",
                  f"Declared license: `{package.get('license') or 'undeclared'}`", "",
                  f"Source: {package.get('repository') or package.get('source') or 'local package'}", "",
                  "Targets: " + ", ".join(sorted(targets[package["id"]])), "",
                  "Notices: " + (", ".join(f"[{labels[d]}](#{labels[d]})" for d in sorted(references)) or "MISSING"), ""]
    lines += ["## Full notice texts", ""]
    for digest in ordered:
        text = texts[digest]
        fence = "`" * max(3, max((len(run) + 1 for run in re.findall(r"`+", text)), default=0))
        lines += [f"### {labels[digest]}", "", f"SHA-256 of UTF-8 notice text: `{digest}`", ""]
        lines.extend(f"- {owner}: `{source}`" for owner, source in sorted(origins[digest]))
        lines += ["", fence + "text", text, fence, ""]
    return "\n".join(lines), missing


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    packages, targets, features = dependency_union(args.manifest.resolve(strict=True))
    document, missing = generate(packages, targets, features)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(document, encoding="utf-8", newline="\n")
    print(f"Wrote {len(packages)} package notices; {len(missing)} missing items: {args.output}")
    for item in missing:
        print("MISSING: " + item, file=sys.stderr)
    # Missing upstream license files require explicit release review, never silent success.
    return 1 if missing else 0


if __name__ == "__main__":
    raise SystemExit(main())
