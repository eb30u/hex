"""Offline regression checks for the fork handoff tools; no account or network needed."""

import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
SCRIPTS = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("handoff_packager", SCRIPTS / "prepare-fork-handoff.py")
packager = importlib.util.module_from_spec(spec)
spec.loader.exec_module(packager)


class ImportTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="hex-handoff-test-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.repo = self.root / "repository"
        self.repo.mkdir()
        self.git("init", "--quiet")
        self.git("config", "user.name", "Handoff test")
        self.git("config", "user.email", "handoff@example.invalid")
        self.git("config", "core.autocrlf", "false")
        (self.repo / "file.txt").write_bytes(b"before\n")
        self.git("add", "--all")
        self.git("commit", "--quiet", "-m", "fixture baseline")
        self.head = self.git("rev-parse", "HEAD").decode().strip()
        (self.repo / "file.txt").write_bytes(b"after\n")
        delta = self.git("diff", "--binary", "--full-index")
        (self.repo / "file.txt").write_bytes(b"before\n")
        self.package = self.root / "package"
        (self.package / "source").mkdir(parents=True)
        (self.package / "source/file.txt").write_bytes(b"after\n")
        (self.package / "changes.patch").write_bytes(delta)
        self.metadata = {
            "schema": 1, "upstream": {"commit": self.head}, "source_files": 1,
            "changes": [{"path": "file.txt", "status": "modified"}],
        }
        self.write_metadata()

    def git(self, *args):
        return subprocess.run(["git", "-C", str(self.repo), *args], check=True, capture_output=True).stdout

    def write_metadata(self):
        (self.package / "PACKAGE.json").write_text(json.dumps(self.metadata), encoding="utf-8")
        names = ["PACKAGE.json", "changes.patch", "source/file.txt"]
        sums = "".join(
            f"{hashlib.sha256((self.package / name).read_bytes()).hexdigest()}  {name}\n"
            for name in names
        )
        (self.package / "SHA256SUMS").write_text(sums, encoding="utf-8")

    def run_import(self, *args):
        return subprocess.run(
            [sys.executable, str(SCRIPTS / "import-fork-handoff.py"), "--package", str(self.package),
             "--repository", str(self.repo), *args], capture_output=True, text=True,
        )

    def test_default_checks_without_changing_the_clone(self):
        result = self.run_import()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.repo / "file.txt").read_bytes(), b"before\n")
        self.assertEqual(self.git("status", "--porcelain"), b"")

    def test_apply_imports_exact_bytes_without_a_commit(self):
        result = self.run_import("--apply")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.repo / "file.txt").read_bytes(), b"after\n")
        self.assertEqual(self.git("rev-parse", "HEAD").decode().strip(), self.head)

    def test_dirty_clone_is_preserved(self):
        (self.repo / "unrelated.txt").write_bytes(b"existing work\n")
        result = self.run_import("--apply")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("not clean", result.stderr)
        self.assertEqual((self.repo / "unrelated.txt").read_bytes(), b"existing work\n")
        self.assertEqual((self.repo / "file.txt").read_bytes(), b"before\n")

    def test_wrong_base_is_refused_without_mutation(self):
        self.metadata["upstream"]["commit"] = "0" * 40
        self.write_metadata()
        result = self.run_import("--apply")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("pinned base", result.stderr)
        self.assertEqual(self.git("status", "--porcelain"), b"")

    def test_tampered_payload_is_refused(self):
        (self.package / "changes.patch").write_bytes(b"tampered\n")
        result = self.run_import("--apply")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Checksum mismatch", result.stderr)
        self.assertEqual(self.git("status", "--porcelain"), b"")

    def test_unlisted_patch_paths_are_refused(self):
        (self.repo / "extra.txt").write_bytes(b"extra\n")
        self.git("add", "--intent-to-add", "extra.txt")
        delta = self.git("diff", "--binary", "--full-index")
        self.git("reset", "--quiet", "--", "extra.txt")
        (self.repo / "extra.txt").unlink()
        with (self.package / "changes.patch").open("ab") as stream:
            stream.write(delta)
        self.write_metadata()
        result = self.run_import("--apply")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Patch file list", result.stderr)
        self.assertEqual(self.git("status", "--porcelain"), b"")

    def test_packager_excludes_unlisted_personal_and_build_files(self):
        (self.repo / ".env").write_text("PRIVATE_SETTING=fixture\n", encoding="utf-8")
        (self.repo / "target").mkdir()
        (self.repo / "target/local-model.gguf").write_bytes(b"fixture")
        cache = self.repo / ".cloudflare/cache/cloudflare-account.json"
        cache.parent.mkdir(parents=True)
        cache.write_bytes(b"fixture public upstream account cache\n")
        tree = {"tree": [{"path": "file.txt", "type": "blob", "mode": "100644",
                          "sha": packager.blob_hash(b"before\n")},
                         {"path": ".cloudflare/cache/cloudflare-account.json", "type": "blob",
                          "mode": "100644", "sha": packager.blob_hash(cache.read_bytes())}]}
        with patch.object(packager, "ADDITIONS", ()):
            _, files, changes = packager.collect(self.repo, tree)
        self.assertEqual(list(files), ["file.txt"])
        self.assertEqual(changes, [])


if __name__ == "__main__":
    unittest.main()
