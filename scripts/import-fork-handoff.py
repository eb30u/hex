"""Verify and optionally apply a Hex handoff to a clean clone at its pinned base.

Default: checks only. --apply changes files, but never commits or publishes.
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import subprocess
import sys


def package_path(root: Path, name: str) -> Path:
    relative = PurePosixPath(name)
    if not name or "\\" in name or relative.is_absolute() or any(
        part in {".", ".."} or ":" in part for part in relative.parts
    ):
        raise ValueError(f"Unsafe package path: {name!r}")
    path = root.joinpath(*relative.parts)
    if not path.resolve().is_relative_to(root.resolve()):
        raise ValueError(f"Package path escapes its root: {name!r}")
    for part in [path, *path.parents]:
        if part == root:
            break
        if part.is_symlink() or getattr(part.lstat(), "st_file_attributes", 0) & 0x400:
            raise ValueError(f"Linked package path: {name!r}")
    return path


def checksum(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def verify_package(root: Path) -> dict:
    # Keep compatibility with Python 3.10 as documented in the guide.
    checksums: dict[str, str] = {}
    for line in (root / "SHA256SUMS").read_text(encoding="utf-8").splitlines():
        digest, name = line.split("  ", 1)
        if len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest):
            raise ValueError("Malformed SHA256SUMS digest")
        if name.casefold() in {entry.casefold() for entry in checksums}:
            raise ValueError(f"Duplicate checksum entry: {name}")
        path = package_path(root, name)
        if not path.is_file() or checksum(path) != digest:
            raise ValueError(f"Checksum mismatch: {name}")
        checksums[name] = digest
    for required in ["PACKAGE.json", "changes.patch"]:
        if required not in checksums:
            raise ValueError(f"Missing checksum: {required}")
    metadata = json.loads((root / "PACKAGE.json").read_text(encoding="utf-8"))
    if metadata.get("schema") != 1:
        raise ValueError("Unsupported handoff schema")
    base = metadata["upstream"]["commit"]
    if len(base) != 40 or any(c not in "0123456789abcdef" for c in base):
        raise ValueError("Invalid upstream commit")
    source_names = {name[7:] for name in checksums if name.startswith("source/")}
    if len(source_names) != metadata["source_files"]:
        raise ValueError("Source file count differs from PACKAGE.json")
    for change in metadata["changes"]:
        name = change["path"]
        package_path(root / "source", name)
        if change["status"] not in {"added", "modified"} or name not in source_names:
            raise ValueError(f"Invalid changed-file entry: {name}")
    print(f"Verified {len(checksums)} package files.")
    return metadata


def git(repository: Path, *arguments: str) -> str:
    result = subprocess.run(
        ["git", "-C", str(repository), *arguments],
        check=True,
        capture_output=True,
        encoding="utf-8",
    )
    return result.stdout.strip()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", required=True, type=Path)
    parser.add_argument("--repository", required=True, type=Path)
    parser.add_argument("--apply", action="store_true", help="Apply after checks; no commit or push")
    args = parser.parse_args()
    package = args.package.resolve()
    repository = args.repository.resolve()
    metadata = verify_package(package)
    if Path(git(repository, "rev-parse", "--show-toplevel")).resolve() != repository:
        raise ValueError("--repository must name the Git repository root")
    if git(repository, "status", "--porcelain", "--untracked-files=normal"):
        raise ValueError("The clone is not clean; preserve and finish its existing work first")
    if git(repository, "rev-parse", "HEAD") != metadata["upstream"]["commit"]:
        raise ValueError("HEAD is not the pinned base; create a feature branch at the commit in PACKAGE.json")
    patch = package / "changes.patch"
    actual = set(git(repository, "apply", "--numstat", str(patch)).splitlines())
    actual_paths = {line.split("\t", 2)[2] for line in actual}
    expected_paths = {change["path"] for change in metadata["changes"]}
    if actual_paths != expected_paths:
        raise ValueError("Patch file list differs from PACKAGE.json")
    git(repository, "apply", "--check", "--whitespace=error-all", str(patch))
    if not args.apply:
        print("Patch check passed. No repository files changed. Add --apply to import.")
        return
    git(repository, "apply", "--whitespace=error-all", str(patch))
    for name in expected_paths:
        if checksum(package_path(repository, name)) != checksum(package / "source" / name):
            raise ValueError(f"Imported file differs from the packaged source: {name}")
    print(f"Imported {len(expected_paths)} files. Review git diff, then stage, test and commit.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        detail = error.stderr if isinstance(error, subprocess.CalledProcessError) else str(error)
        print(f"Handoff import stopped: {detail}", file=sys.stderr)
        sys.exit(1)
