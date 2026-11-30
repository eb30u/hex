"""Build and verify a source-only Hex handoff ZIP, without publishing anything.

Uses a pinned public upstream tree as an allowlist. Requires Python 3.10+ and Git.
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys
import tempfile
import urllib.request
import zipfile

UPSTREAM = "https://github.com/anomalyco/hex"
BASE = "b6cddafaca648a8bcba354b7e4fb4f50756336b7"
EXCLUDED_UPSTREAM_PREFIXES = (".cloudflare/cache/",)
ADDITIONS = (
    "FORK_HANDOFF_FA.md",
    "docs/plans/cloud-stt-progress.md",
    "scripts/import-fork-handoff.py",
    "scripts/prepare-fork-handoff.py",
    "scripts/test-fork-handoff.py",
    "src/desktop/i18n/cloud_stt.rs",
    "src/rune_ui/cloud_stt.rs",
    "src/transcription/cloud.rs",
    "src/transcription/cloud/protocol.rs",
    "src/transcription/cloud/rotation.rs",
    "src/transcription/cloud/tests.rs",
    "src/transcription/engine/cloud.rs",
)
SECRET_PATTERNS = (
    rb"AIza[0-9A-Za-z_-]{35}",
    rb"gh[pousr]_[0-9A-Za-z_]{25,}",
    rb"github_pat_[0-9A-Za-z_]{40,}",
    rb"\bsk-(?:proj-|ant-)?[0-9A-Za-z_-]{32,}",
    rb"-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----",
)


def download(url: str) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": "Hex-fork-handoff"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return response.read()


def blob_hash(data: bytes) -> str:
    return hashlib.sha1(b"blob " + str(len(data)).encode("ascii") + b"\0" + data).hexdigest()


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def git(directory: Path, *arguments: str) -> bytes:
    return subprocess.run(
        ["git", "-C", str(directory), *arguments], check=True, capture_output=True
    ).stdout


def safe_path(root: Path, name: str) -> Path:
    relative = PurePosixPath(name)
    if relative.is_absolute() or "\\" in name or any(
        part in {".", "..", ".git", "target", "node_modules", "__pycache__"}
        or ":" in part for part in relative.parts
    ):
        raise ValueError(f"Disallowed source path: {name}")
    result = root.joinpath(*relative.parts)
    if not result.resolve().is_relative_to(root.resolve()):
        raise ValueError(f"Source path escapes its root: {name}")
    for part in [result, *result.parents]:
        if part == root:
            break
        if part.is_symlink() or getattr(part.lstat(), "st_file_attributes", 0) & 0x400:
            raise ValueError(f"Linked source path: {name}")
    return result


def collect(root: Path, tree: dict) -> tuple[dict, dict, list]:
    tracked = {
        item["path"]: item for item in tree["tree"]
        if item["type"] == "blob" and not item["path"].startswith(EXCLUDED_UPSTREAM_PREFIXES)
    }
    files: dict[str, bytes] = {}
    changes = []
    for name in sorted(set(tracked) | set(ADDITIONS)):
        path = safe_path(root, name)
        data = path.read_bytes()
        if name in tracked and tracked[name]["mode"] not in {"100644", "100755"}:
            raise ValueError(f"Unsupported upstream file mode: {name}")
        files[name] = data
        status = "added" if name not in tracked else "modified"
        if status == "added" or blob_hash(data) != tracked[name]["sha"]:
            # Public upstream signing helpers contain PEM template markers.
            # Inspect newly introduced content; unchanged public blobs are hash-verified.
            for pattern in SECRET_PATTERNS:
                if re.search(pattern, data):
                    raise ValueError(f"Possible credential/private key in {name}; inspect before packaging")
            if name.startswith((".github/", "src/updater")) or name.endswith(".entitlements"):
                raise ValueError(f"Unexpected release/security boundary change: {name}")
            changes.append({"path": name, "status": status, "sha256": sha256(data)})
    return tracked, files, changes


def make_patch(tracked: dict, files: dict, changes: list, temp: Path) -> bytes:
    originals = {}

    def fetch(change: dict) -> tuple[str, bytes]:
        name = change["path"]
        data = download(f"https://raw.githubusercontent.com/anomalyco/hex/{BASE}/{name}")
        if blob_hash(data) != tracked[name]["sha"]:
            raise ValueError(f"Upstream baseline blob checksum mismatch: {name}")
        return name, data

    with ThreadPoolExecutor(max_workers=6) as pool:
        originals.update(pool.map(fetch, [c for c in changes if c["status"] == "modified"]))
    baseline = temp / "patch-base"
    verify = temp / "patch-verify"
    baseline.mkdir()
    verify.mkdir()
    for directory in [baseline, verify]:
        git(directory, "init", "--quiet")
        git(directory, "config", "core.autocrlf", "false")
        git(directory, "config", "core.filemode", "false")
        for name, data in originals.items():
            path = directory / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        git(directory, "add", "--all")
    for change in changes:
        path = baseline / change["path"]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(files[change["path"]])
    git(baseline, "add", "--intent-to-add", "--all")
    patch = git(baseline, "diff", "--binary", "--full-index", "--no-ext-diff")
    patch_path = temp / "changes.patch"
    patch_path.write_bytes(patch)
    git(verify, "apply", "--check", "--whitespace=error-all", str(patch_path))
    git(verify, "apply", "--whitespace=error-all", str(patch_path))
    for change in changes:
        if (verify / change["path"]).read_bytes() != files[change["path"]]:
            raise ValueError(f"Patch replay differs from source: {change['path']}")
    actual_paths = {
        line.split("\t", 2)[2]
        for line in git(verify, "apply", "--numstat", str(patch_path)).decode().splitlines()
    }
    if actual_paths != {change["path"] for change in changes}:
        raise ValueError("Generated patch does not cover exactly the changed files")
    return patch


def json_bytes(value: object) -> bytes:
    return (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")


def write_archive(output: Path, entries: dict[str, bytes], modes: dict[str, int]) -> None:
    if len({name.casefold() for name in entries}) != len(entries):
        raise ValueError("Archive has case-insensitive filename collisions")
    checksum_text = "".join(f"{sha256(data)}  {name}\n" for name, data in sorted(entries.items()))
    entries["SHA256SUMS"] = checksum_text.encode("utf-8")
    staged = output.with_suffix(output.suffix + ".partial")
    try:
        with zipfile.ZipFile(staged, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
            for name, data in sorted(entries.items()):
                info = zipfile.ZipInfo(f"hex-api-stt-handoff/{name}", (2026, 11, 30, 0, 0, 0))
                info.create_system = 3
                info.external_attr = (0o100000 | modes.get(name, 0o644)) << 16
                info.compress_type = zipfile.ZIP_DEFLATED
                archive.writestr(info, data, compresslevel=6)
        with zipfile.ZipFile(staged) as archive:
            bad = archive.testzip()
            if bad:
                raise ValueError(f"ZIP CRC verification failed: {bad}")
            for name, data in entries.items():
                if sha256(archive.read(f"hex-api-stt-handoff/{name}")) != sha256(data):
                    raise ValueError(f"ZIP content mismatch: {name}")
        os.replace(staged, output)
    finally:
        if staged.exists():
            staged.unlink()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--tree-cache", type=Path, help="Previously downloaded pinned tree JSON")
    parser.add_argument("--previews", type=Path, help="Folder containing hex-api-{dark,light}-full.png")
    parser.add_argument("--overwrite", action="store_true")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    output = args.output.resolve()
    if output.exists() and not args.overwrite:
        raise ValueError("Output already exists; choose a new name or pass --overwrite")
    output.parent.mkdir(parents=True, exist_ok=True)
    if args.tree_cache:
        cached = json.loads(args.tree_cache.read_text(encoding="utf-8"))
        if cached["base"] != BASE:
            raise ValueError("The cached tree is for a different base")
        tree = cached["tree"]
    else:
        tree = json.loads(download(f"https://api.github.com/repos/anomalyco/hex/git/trees/{BASE}?recursive=1"))
    if tree.get("truncated"):
        raise ValueError("The upstream tree is truncated")
    tracked, files, changes = collect(root, tree)
    print(f"Pinned baseline: {BASE}; {len(files)} source files, {len(changes)} changed/added.", flush=True)
    with tempfile.TemporaryDirectory(prefix="hex-handoff-", dir=output.parent) as folder:
        patch = make_patch(tracked, files, changes, Path(folder))
        print("Patch replay verified against all changed source bytes.", flush=True)
        entries = {f"source/{name}": data for name, data in files.items()}
        entries["changes.patch"] = patch
        entries["START_HERE_FA.md"] = files["FORK_HANDOFF_FA.md"]
        entries["tools/import-fork-handoff.py"] = files["scripts/import-fork-handoff.py"]
        if args.previews:
            for theme in ["dark", "light"]:
                entries[f"previews/api-speech-models-{theme}.png"] = (
                    args.previews / f"hex-api-{theme}-full.png"
                ).read_bytes()
        entries["PACKAGE.json"] = json_bytes({
            "schema": 1,
            "name": "Hex API speech models source handoff",
            "date": "2026-11-30",
            "upstream": {"repository": UPSTREAM, "branch": "dev", "commit": BASE, "tree": tree["sha"]},
            "source_files": len(files),
            "unchanged_upstream_files": len(files) - len(changes),
            "excluded_public_upstream_files": [
                item["path"] for item in tree["tree"]
                if item["type"] == "blob" and item["path"].startswith(EXCLUDED_UPSTREAM_PREFIXES)
            ],
            "changes": changes,
            "verification": {
                "patch_replayed_byte_for_byte": True,
                "credential_pattern_scan": "changed/added source passed; unchanged public upstream blobs hash-verified; not a security audit",
                "targeted_windows_tests": "934 distinct selected cases passed across two isolated runs",
                "rust_format_and_binary_clippy": "passed before handoff documentation/tool additions",
                "linux_goldens": "pending; native dependencies unavailable on the build machine",
                "live_provider_transcription": "not exercised; no provider credentials supplied",
            },
            "excluded": [".git", "target", "build output", "unlisted local files", "personal settings/history", "downloaded models"],
        })
        modes = {f"source/{name}": int(item["mode"][-3:], 8) for name, item in tracked.items()}
        write_archive(output, entries, modes)
    digest = hashlib.sha256()
    with output.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    output.with_suffix(output.suffix + ".sha256").write_text(
        f"{digest.hexdigest()}  {output.name}\n", encoding="utf-8"
    )
    print(json.dumps({"zip": str(output), "bytes": output.stat().st_size,
                      "sha256": digest.hexdigest(), "source_files": len(files),
                      "changed_files": len(changes)}, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        detail = error.stderr.decode(errors="replace") if isinstance(error, subprocess.CalledProcessError) else str(error)
        print(f"Handoff packaging stopped: {detail}", file=sys.stderr)
        sys.exit(1)
