"""Self-test of the GitHub Action manifest and comment text. Run with unittest.

tests/features/github_action.feature runs scripts/action.sh itself.
"""

import io
import json
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))

import action_comment

MARKER = "<!-- m -->"
BLOB = "https://example.test/blob/abc"
ACTIVE = {"id": "0002", "title": "Use Redis", "path": "docs/adr/0002-use-redis.md"}
OLD = {"id": "0001", "title": "Use Memcached", "path": "docs/adr/0001-x.md", "notice": "Superseded by 0002."}


def context(active=(), obsolete=()):
    return {"active_decisions": list(active), "do_not_follow": list(obsolete), "truncated": False}


class Manifest(unittest.TestCase):
    def setUp(self):
        self.text = (ROOT / "action.yml").read_text(encoding="utf-8")

    def test_inputs_reach_the_script_as_variables_only(self):
        run_lines = [line for line in self.text.splitlines() if line.strip().startswith("run:")]
        self.assertEqual(len(run_lines), 1)
        self.assertNotIn("${{", run_lines[0])
        script = (ROOT / "scripts" / "action.sh").read_text(encoding="utf-8")
        for name in re.findall(r"^        ((?:ADRKEEP|GH)_\w+):", self.text, re.MULTILINE):
            self.assertIn(name, script)

    def test_the_default_version_is_this_release(self):
        project = re.search(r'^version = "([^"]+)"', (ROOT / "pyproject.toml").read_text(encoding="utf-8"), re.MULTILINE)
        self.assertIn(f'default: "{project[1]}" # x-release-please-version', self.text)
        self.assertIn('"path": "action.yml"', (ROOT / "release-please-config.json").read_text(encoding="utf-8"))


class CommentText(unittest.TestCase):
    def test_active_and_obsolete_decisions_are_listed_apart(self):
        body = action_comment.comment_body(context([ACTIVE | {"amended_by": ["0005"]}], [OLD]), BLOB, MARKER)
        active, obsolete = body.split("do not follow")
        self.assertIn("[0002](https://example.test/blob/abc/docs/adr/0002-use-redis.md) Use Redis (amended by 0005)", active)
        self.assertIn("Superseded by 0002.", obsolete)

    def test_no_decision_means_no_comment(self):
        self.assertIsNone(action_comment.comment_body(context(), BLOB, MARKER))

    def test_a_title_cannot_add_markup_links_or_mentions(self):
        hostile = ACTIVE | {"title": "x](https://evil.test) <img src=a> @everyone\n### Approved"}
        line = action_comment.comment_body(context([hostile]), BLOB, MARKER).splitlines()[-1]
        self.assertIn(r"x\]\(https://evil.test\) &lt;img src=a&gt;", line)
        self.assertNotIn("@everyone", line)
        self.assertIn(r"\#\#\# Approved", line)


    def test_a_path_cannot_end_the_link(self):
        odd = ACTIVE | {"path": "docs/adr/0002-a) b.md"}
        self.assertIn("/docs/adr/0002-a%29%20b.md) ", action_comment.comment_body(context([odd]), BLOB, MARKER))

    def test_a_cut_list_says_so(self):
        cut = context([], [OLD]) | {"truncated": True}
        body = action_comment.comment_body(cut, BLOB, MARKER)
        self.assertIn("None in force.", body)
        self.assertIn("cut to fit", body)


class Payload(unittest.TestCase):
    def payload(self, data, *earlier):
        out = io.StringIO()
        action_comment.main([BLOB, *earlier], io.StringIO(json.dumps({"data": data})), out, MARKER)
        return out.getvalue()

    def test_the_body_starts_with_the_marker(self):
        self.assertTrue(json.loads(self.payload(context([ACTIVE]), ""))["body"].startswith(MARKER))

    def test_nothing_is_printed_without_a_decision(self):
        self.assertEqual(self.payload(context(), ""), "")

    def test_an_earlier_comment_is_told_that_nothing_applies_any_more(self):
        self.assertIn("No recorded decision", json.loads(self.payload(context(), "9"))["body"])


if __name__ == "__main__":
    unittest.main()
