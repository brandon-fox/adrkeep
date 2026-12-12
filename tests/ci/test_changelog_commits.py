"""#107: CHANGELOG commit links are checked against git history, not over HTTP."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import check_changelog_commits as ccc

SHA = "a512ee536b162ce05fe322ea8f1f66b310cfacaf"


def git(cwd, *args):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()


class Extraction(unittest.TestCase):
    def test_finds_this_repos_commit_links_only(self):
        text = (
            f"* fix ([a512ee5](https://github.com/brandon-fox/adrkeep/commit/{SHA}))\n"
            f"* dup ([a512ee5](https://github.com/brandon-fox/adrkeep/commit/{SHA}))\n"
            "* other (https://github.com/someone/else/commit/b4e3fb707a7f925896b873af511d48672f3717a8)\n"
            "* compare (https://github.com/brandon-fox/adrkeep/compare/v0.1.0...v0.1.1)\n"
        )
        self.assertEqual(ccc.commit_shas(text), [SHA])


class Verification(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Path(self.tmp.name)
        git(self.repo, "init", "-q")
        git(self.repo, "-c", "user.name=t", "-c", "user.email=t@example.invalid", "commit", "-q", "--allow-empty", "-m", "x")
        self.head = git(self.repo, "rev-parse", "HEAD")

    def tearDown(self):
        self.tmp.cleanup()

    def test_existing_commit_passes_and_made_up_sha_fails(self):
        made_up = "0123456789abcdef0123456789abcdef01234567"
        self.assertEqual(ccc.missing_commits([self.head, made_up], self.repo), [made_up])

    def test_main_reports_missing_commits_with_exit_1(self):
        changelog = self.repo / "CHANGELOG.md"
        changelog.write_text(f"* x (https://github.com/brandon-fox/adrkeep/commit/{'f' * 40})\n")
        self.assertEqual(ccc.main([str(changelog), "--repo", str(self.repo)]), 1)
        changelog.write_text(f"* x (https://github.com/brandon-fox/adrkeep/commit/{self.head})\n")
        self.assertEqual(ccc.main([str(changelog), "--repo", str(self.repo)]), 0)


class LinksWorkflow(unittest.TestCase):
    def setUp(self):
        self.steps = yaml.safe_load((ROOT / ".github/workflows/links.yml").read_text())["jobs"]["links"]["steps"]

    def test_checkout_has_full_history(self):
        checkout = next(s for s in self.steps if str(s.get("uses", "")).startswith("actions/checkout@"))
        self.assertEqual(checkout["with"]["fetch-depth"], 0)

    def test_commit_links_are_checked_offline_not_by_lychee(self):
        runs = [s.get("run", "") for s in self.steps]
        self.assertTrue(any("scripts/check_changelog_commits.py" in r for r in runs))
        lychee = next(r for r in runs if r.startswith("lychee"))
        self.assertIn("--exclude '^https://github\\.com/brandon-fox/adrkeep/commit/'", lychee)


if __name__ == "__main__":
    unittest.main()
