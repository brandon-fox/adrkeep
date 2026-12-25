"""Self-test of the GitHub Action (action.yml, scripts/action.py). Run with unittest."""

import json
import re
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))

import action

ACTIVE = {"id": "0002", "title": "Use Redis", "path": "docs/adr/0002-use-redis.md"}
OLD = {"id": "0001", "title": "Use Memcached", "path": "docs/adr/0001-x.md", "notice": "Superseded by 0002."}


def context(active=(), obsolete=()):
    return {"active_decisions": list(active), "do_not_follow": list(obsolete), "truncated": False}


class Audit(unittest.TestCase):
    # @req:packaging-and-compat/github-action-audits-pull-requests
    def test_a_pull_request_is_compared_with_its_base(self):
        env = {"ADRKEEP_CHANGED_ONLY": "true", "ADRKEEP_DENY_WARNINGS": "true"}
        self.assertEqual(
            action.audit_args(env, "origin/main"),
            ["audit", "--format", "github", "--pre-merge", "--base", "origin/main", "--changed-only", "--deny-warnings"],
        )

    def test_a_push_audits_everything(self):
        self.assertEqual(action.audit_args({"ADRKEEP_CHANGED_ONLY": "true"}, None), ["audit", "--format", "github"])

    def test_a_shallow_checkout_is_an_error_before_anything_is_installed(self):
        self.assertEqual(action.main({"GITHUB_BASE_REF": "no-such-branch"}), 2)

    def test_package_wins_over_version(self):
        self.assertEqual(action.requirement({"ADRKEEP_VERSION": "1.2.3", "ADRKEEP_PACKAGE": ""}), "adrkeep==1.2.3")
        self.assertEqual(action.requirement({"ADRKEEP_VERSION": "1.2.3", "ADRKEEP_PACKAGE": "a.whl"}), "a.whl")


class Manifest(unittest.TestCase):
    def setUp(self):
        self.text = (ROOT / "action.yml").read_text(encoding="utf-8")

    def test_inputs_reach_the_script_as_variables_only(self):
        run_lines = [line for line in self.text.splitlines() if line.strip().startswith("run:")]
        self.assertEqual(len(run_lines), 1)
        self.assertNotIn("${{", run_lines[0])
        script = (ROOT / "scripts" / "action.py").read_text(encoding="utf-8")
        for name in re.findall(r"^        (ADRKEEP_\w+):", self.text, re.MULTILINE):
            self.assertIn(name, script)

    def test_the_default_version_is_this_release(self):
        project = re.search(r'^version = "([^"]+)"', (ROOT / "pyproject.toml").read_text(encoding="utf-8"), re.MULTILINE)
        self.assertIn(f'default: "{project[1]}" # x-release-please-version', self.text)
        self.assertIn('"path": "action.yml"', (ROOT / "release-please-config.json").read_text(encoding="utf-8"))


class CommentText(unittest.TestCase):
    # @req:packaging-and-compat/github-action-keeps-one-decisions-comment
    def test_active_and_obsolete_decisions_are_listed_apart(self):
        body = action.comment_body(context([ACTIVE | {"amended_by": ["0005"]}], [OLD]), "https://example.test/blob/abc")
        active, obsolete = body.split("do not follow")
        self.assertIn("[0002](https://example.test/blob/abc/docs/adr/0002-use-redis.md) Use Redis (amended by 0005)", active)
        self.assertIn("Superseded by 0002.", obsolete)

    def test_no_decision_means_no_comment(self):
        self.assertIsNone(action.comment_body(context(), "https://example.test"))

    def test_a_title_cannot_add_markup_links_or_mentions(self):
        hostile = ACTIVE | {"title": "x](https://evil.test) <img src=a> @everyone\n### Approved"}
        line = action.comment_body(context([hostile]), "https://example.test").splitlines()[-1]
        self.assertIn(r"x\]\(https://evil.test\) &lt;img src=a&gt;", line)
        self.assertNotIn("@everyone", line)
        self.assertIn(r"\#\#\# Approved", line)


class FakeGitHub(BaseHTTPRequestHandler):
    def reply(self, payload):
        self.send_response(200)
        self.end_headers()
        self.wfile.write(json.dumps(payload).encode())

    def do_GET(self):
        self.reply(self.server.comments if self.path.endswith("page=1") else [])

    def write(self):
        payload = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.writes.append((self.command, self.path, payload["body"]))
        self.reply({})

    do_POST = do_PATCH = write

    def log_message(self, *_):
        """Keep the test output quiet."""


class CommentApi(unittest.TestCase):
    def setUp(self):
        self.server = HTTPServer(("127.0.0.1", 0), FakeGitHub)
        self.server.comments, self.server.writes = [], []
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        self.github = action.GitHub(f"http://127.0.0.1:{self.server.server_port}", "o/r", "t")

    def test_the_first_run_posts_and_the_next_updates(self):
        self.github.upsert(7, "body")
        self.server.comments = [{"id": 9, "user": {"type": "Bot"}, "body": f"{action.MARKER}\nold"}]
        self.github.upsert(7, "newer")
        self.github.upsert(7, None)
        methods = [(method, path) for method, path, _ in self.server.writes]
        update = ("PATCH", "/repos/o/r/issues/comments/9")
        self.assertEqual(methods, [("POST", "/repos/o/r/issues/7/comments"), update, update])
        self.assertIn("No recorded decision", self.server.writes[-1][2])

    def test_a_person_pasting_the_marker_is_left_alone(self):
        self.server.comments = [{"id": 9, "user": {"type": "User"}, "body": f"{action.MARKER} mine"}]
        self.github.upsert(7, None)
        self.assertEqual(self.server.writes, [])
        self.github.upsert(7, "body")
        self.assertEqual([method for method, _, _ in self.server.writes], ["POST"])


if __name__ == "__main__":
    unittest.main()
