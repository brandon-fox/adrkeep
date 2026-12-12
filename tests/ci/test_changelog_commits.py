"""#107: CHANGELOG commit links are checked against git history, not over HTTP."""

import contextlib
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import check_changelog_commits as ccc

SHA = "a512ee536b162ce05fe322ea8f1f66b310cfacaf"


@contextlib.contextmanager
def tempfile_changelog(text):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "CHANGELOG.md"
        path.write_text(text, encoding="utf-8")
        yield str(path)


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
    known = (SHA, "0123456789abcdef0123456789abcdef01234567")

    def test_full_and_abbreviated_shas_resolve_and_made_up_ones_fail(self):
        made_up = "f" * 40
        self.assertEqual(ccc.missing_commits([SHA, "a512ee5", made_up, "fffffff"], self.known), [made_up, "fffffff"])

    def test_main_exit_codes(self):
        with tempfile_changelog(f"* x (https://github.com/brandon-fox/adrkeep/commit/{'f' * 40})\n") as path:
            self.assertEqual(ccc.main([path], stdin=list(self.known)), 1)
            self.assertEqual(ccc.main([path], stdin=[]), 2)
        with tempfile_changelog(f"* x (https://github.com/brandon-fox/adrkeep/commit/{SHA})\n") as path:
            self.assertEqual(ccc.main([path], stdin=list(self.known)), 0)


class LinksWorkflow(unittest.TestCase):
    def setUp(self):
        self.steps = yaml.safe_load((ROOT / ".github/workflows/links.yml").read_text())["jobs"]["links"]["steps"]

    def test_checkout_has_full_history(self):
        checkout = next(s for s in self.steps if str(s.get("uses", "")).startswith("actions/checkout@"))
        self.assertEqual(checkout["with"]["fetch-depth"], 0)

    def test_commit_links_are_checked_offline_not_by_lychee(self):
        runs = [s.get("run", "") for s in self.steps]
        self.assertTrue(
            any("git rev-list --all | python3 scripts/check_changelog_commits.py CHANGELOG.md" in r for r in runs)
        )
        lychee = next(r for r in runs if r.startswith("lychee"))
        self.assertIn("--exclude '^https://github\\.com/brandon-fox/adrkeep/commit/'", lychee)


if __name__ == "__main__":
    unittest.main()
