"""What the GitHub Action (`action.yml`) runs: install adrkeep, audit, and optionally comment.

Standard library only. Settings arrive as ADRKEEP_* variables, never through shell text, so a
branch name or ADR title from a pull request cannot become a command.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
import venv
from pathlib import Path

MARKER = "<!-- adrkeep:decisions -->"
CONTEXT_BUDGET = "20000"


def flag(env, name):
    return env.get(name, "").strip().lower() == "true"


def requirement(env):
    return env.get("ADRKEEP_PACKAGE", "").strip() or f"adrkeep=={env['ADRKEEP_VERSION'].strip()}"


def install(package, folder):
    """Installs into a private environment and returns the adrkeep executable."""
    venv.create(folder, with_pip=True)
    windows = os.name == "nt"
    scripts = Path(folder) / ("Scripts" if windows else "bin")
    suffix = ".exe" if windows else ""
    pip = [str(scripts / f"python{suffix}"), "-m", "pip", "install", "--quiet"]
    subprocess.run([*pip, "--disable-pip-version-check", "--only-binary", ":all:", "--", package], check=True)
    return str(scripts / f"adrkeep{suffix}")


def audit_args(env, base):
    args = ["audit", "--format", "github"]
    if base:
        args += ["--pre-merge", "--base", base]
        if flag(env, "ADRKEEP_CHANGED_ONLY"):
            args.append("--changed-only")
    if flag(env, "ADRKEEP_DENY_WARNINGS"):
        args.append("--deny-warnings")
    return args


def base_exists(base):
    found = subprocess.run(["git", "rev-parse", "--verify", "--quiet", base], capture_output=True, check=False)
    return found.returncode == 0


def plain(text):
    """Text from a pull request as literal Markdown: no HTML, links, formatting or mentions."""
    text = " ".join(str(text).split()).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    text = re.sub(r"([\\`*_{}\[\]()#+!|~])", r"\\\1", text)
    return text.replace("@", "@\u200b")


def comment_body(context, blob_url):
    """The comment, or None when no decision covers the change."""

    def link(record):
        path = urllib.request.pathname2url(record["path"]) if os.name != "nt" else record["path"]
        return f"[{plain(record['id'])}]({blob_url}/{path.replace(')', '%29')})"

    def amended(record):
        ids = ", ".join(record.get("amended_by", []))
        return f" (amended by {ids})" if ids else ""

    active = [f"- {link(r)} {plain(r['title'])}{amended(r)}" for r in context["active_decisions"]]
    obsolete = [f"- {link(r)} {plain(r['title'])}: {plain(r['notice'])}" for r in context["do_not_follow"]]
    if not active and not obsolete:
        return None
    parts = [MARKER, "### Decisions that cover this change"]
    parts += active or ["None in force."]
    if obsolete:
        parts += ["", "**No longer in force, do not follow**", *obsolete]
    if context.get("truncated"):
        parts += ["", "The list was cut to fit; run `adrkeep context --diff` for all of it."]
    return "\n".join(parts)


class GitHub:
    def __init__(self, api, repo, token):
        self.base = f"{api}/repos/{repo}"
        self.token = token

    def call(self, method, path, payload=None):
        request = urllib.request.Request(
            f"{self.base}{path}",
            method=method,
            data=None if payload is None else json.dumps(payload).encode(),
            headers={
                "Authorization": f"Bearer {self.token}",
                "Accept": "application/vnd.github+json",
                "Content-Type": "application/json",
                "User-Agent": "adrkeep-action",
            },
        )
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)

    def own_comment(self, number):
        """Id of the action's earlier comment. A person can paste the marker, so only bots count."""
        page = 1
        while True:
            comments = self.call("GET", f"/issues/{number}/comments?per_page=100&page={page}")
            for comment in comments:
                if comment["user"]["type"] == "Bot" and comment["body"].startswith(MARKER):
                    return comment["id"]
            if len(comments) < 100:
                return None
            page += 1

    def upsert(self, number, body):
        existing = self.own_comment(number)
        if existing is not None:
            body = body or f"{MARKER}\nNo recorded decision covers this change any more."
            self.call("PATCH", f"/issues/comments/{existing}", {"body": body})
        elif body is not None:
            self.call("POST", f"/issues/{number}/comments", {"body": body})


def post_comment(env, adrkeep, base):
    event = json.loads(Path(env["GITHUB_EVENT_PATH"]).read_text(encoding="utf-8"))
    pull = event["pull_request"]
    args = [adrkeep, "context", "--diff", base, "--json", "--token-budget", CONTEXT_BUDGET]
    report = subprocess.run(args, capture_output=True, check=True)
    repo = env["GITHUB_REPOSITORY"]
    blob_url = f"{env['GITHUB_SERVER_URL']}/{repo}/blob/{pull['head']['sha']}"
    body = comment_body(json.loads(report.stdout)["data"], blob_url)
    try:
        GitHub(env["GITHUB_API_URL"], repo, env["ADRKEEP_TOKEN"]).upsert(pull["number"], body)
    except urllib.error.HTTPError as error:
        # Pull requests from forks get a read-only token. The audit result still stands.
        print(f"::warning title=adrkeep::The decisions comment was not posted (HTTP {error.code}). "
              "The job needs `pull-requests: write`, which pull requests from forks never get.")


def main(env=os.environ):
    branch = env.get("GITHUB_BASE_REF", "")
    base = f"origin/{branch}" if branch else None
    if base and not base_exists(base):
        print(f"::error title=adrkeep::{base} is not in this checkout. Set `fetch-depth: 0` on actions/checkout.")
        return 2
    with tempfile.TemporaryDirectory(dir=env.get("RUNNER_TEMP")) as folder:
        adrkeep = install(requirement(env), folder)
        sys.stdout.flush()
        result = subprocess.run([adrkeep, *audit_args(env, base)], check=False).returncode
        if result == 0:
            print("adrkeep: the audit passed.")
        if base and flag(env, "ADRKEEP_COMMENT"):
            post_comment(env, adrkeep, base)
    return result


if __name__ == "__main__":
    sys.exit(main())
