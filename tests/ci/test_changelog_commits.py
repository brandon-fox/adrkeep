"""#107: CHANGELOG commit links are checked against git history, not over HTTP."""

import contextlib
import io
import json
import sys
import unittest
from pathlib import Path
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import check_changelog_commits as ccc
import unreleased_compare as urc

SHA = "a512ee536b162ce05fe322ea8f1f66b310cfacaf"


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

    def test_exit_codes(self):
        missing = f"* x (https://github.com/brandon-fox/adrkeep/commit/{'f' * 40})\n"
        present = f"* x (https://github.com/brandon-fox/adrkeep/commit/{SHA})\n"
        self.assertEqual(ccc.check(missing, list(self.known)), 1)
        self.assertEqual(ccc.check(missing, []), 2)
        self.assertEqual(ccc.check(present, list(self.known)), 0)

    def test_reads_the_repository_changelog(self):
        self.assertEqual(ccc.CHANGELOG, ROOT / "CHANGELOG.md")


class LinksWorkflow(unittest.TestCase):
    def setUp(self):
        self.steps = yaml.safe_load((ROOT / ".github/workflows/links.yml").read_text())["jobs"]["links"]["steps"]

    def test_checkout_has_full_history(self):
        checkout = next(s for s in self.steps if str(s.get("uses", "")).startswith("actions/checkout@"))
        self.assertEqual(checkout["with"]["fetch-depth"], 0)

    def test_commit_links_are_checked_offline_not_by_lychee(self):
        runs = [s.get("run", "") for s in self.steps]
        self.assertTrue(
            any("git rev-list --all | python3 scripts/check_changelog_commits.py" in r for r in runs)
        )
        lychee = next(r for r in runs if "lychee " in r)
        self.assertIn("--exclude '^https://github\\.com/brandon-fox/adrkeep/commit/'", lychee)
        self.assertIn("git tag | python3 scripts/unreleased_compare.py", lychee)
        self.assertNotIn("adrkeep/compare/'", lychee, "published compare links must stay checked")


class UnreleasedCompare(unittest.TestCase):
    """The release PR's vPREV...vNEXT link is skipped only until vNEXT is tagged."""

    def test_untagged_release_excludes_only_its_compare_link(self):
        pattern = urc.unreleased_pattern("0.1.1", ["v0.1.0"])
        self.assertRegex("https://github.com/brandon-fox/adrkeep/compare/v0.1.0...v0.1.1", pattern)
        self.assertNotRegex("https://github.com/brandon-fox/adrkeep/compare/v0.1.0...v0.1.0", pattern)
        self.assertNotRegex("https://github.com/brandon-fox/adrkeep/compare/v0.1.0...v0.1.10", pattern)

    def test_tagged_release_keeps_every_compare_link_checked(self):
        self.assertEqual(urc.unreleased_pattern("0.1.0", ["final-all", "v0.1.0"]), "")

    def test_reads_the_release_please_manifest(self):
        self.assertEqual(urc.MANIFEST, ROOT / ".release-please-manifest.json")

    def test_main_prints_the_pattern_only_while_the_tag_is_missing(self):
        version = json.loads(urc.MANIFEST.read_text(encoding="utf-8"))["."]
        for tags, expected in ((f"v{version}\n", ""), ("", urc.unreleased_pattern(version, []) + "\n")):
            with self.subTest(tags=tags), mock.patch("sys.stdin", io.StringIO(tags)):
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    self.assertEqual(urc.main(), 0)
                self.assertEqual(out.getvalue(), expected)


if __name__ == "__main__":
    unittest.main()
