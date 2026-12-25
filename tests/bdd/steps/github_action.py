"""Steps for scripts/action.sh. pip and the GitHub API are stand-ins that log what they were
asked; adrkeep, git and the comment text are real."""

import json
import os
import shutil
from pathlib import Path

import pytest
from pytest_bdd import given, parsers, then, when
from support import REPO_ROOT, TYPES, adrkeep_bin, split_args

from .git import git_init

# `python3 -m venv DIR` makes an environment whose pip only logs and whose adrkeep is the real one.
PYTHON = """#!/usr/bin/env bash
if [[ "$3" != venv ]]; then exec "$REAL_PYTHON" "$@"; fi
mkdir -p "$4/bin"
printf '#!/usr/bin/env bash\\necho "${@: -1}" >>"$LOG_DIR/installed"\\n' >"$4/bin/python"
printf '#!/usr/bin/env bash\\necho "$*" >>"$LOG_DIR/ran"\\nexec "$REAL_ADRKEEP" "$@"\\n' >"$4/bin/adrkeep"
chmod +x "$4/bin/python" "$4/bin/adrkeep"
"""
# `gh api` answers a read from comments.json and logs a write; without comments.json it is refused.
GH = """#!/usr/bin/env bash
[[ -f "$LOG_DIR/comments.json" ]] || exit 1
if [[ "$2" == --paginate ]]; then exec jq -r "$5" "$LOG_DIR/comments.json"; fi
{ echo "$4 $5"; cat; } >>"$LOG_DIR/sent"
"""


def P(text: str):
    return parsers.parse(text, extra_types=TYPES)


@pytest.fixture
def logs(world) -> Path:
    return world.new_dir()


def logged(logs: Path, name: str) -> list[str]:
    path = logs / name
    return path.read_text(encoding="utf-8").splitlines() if path.exists() else []


@given(P("a pull request that changes {rel:q}"))
def _(world, logs, rel):
    if os.name == "nt":
        pytest.skip("the stand-ins are POSIX scripts; wheel.yml runs the action on Windows")
    # The shared ADR fixture names a made-up archetype; this repository has to pass the audit.
    for record in (world.repo / "docs" / "adr").glob("0*.md"):
        record.write_text(record.read_text(encoding="utf-8").replace("archetype: m2", "archetype: default"))
    world.run(["index"])
    git_init(world, "main", "Test User", "test@example.com")
    world.git("add", "-A")
    world.git("commit", "-m", "chore: baseline")
    world.git("update-ref", "refs/remotes/origin/main", "HEAD")
    world.write(rel, "retry = 1\n")
    world.git("add", "-A")
    world.git("commit", "-m", "feat: change")
    (logs / "comments.json").write_text("[]")
    for name, text in (("python3", PYTHON), ("gh", GH)):
        (logs / name).write_text(text)
        (logs / name).chmod(0o755)


@given(P("the pull request has comment {first:d} by a {one:q} and comment {second:d} by a {two:q}, both with the marker"))
def _(logs, first, one, second, two):
    marker = "<!-- adrkeep:decisions -->"
    comments = [{"id": i, "user": {"type": t}, "body": marker} for i, t in ((first, one), (second, two))]
    (logs / "comments.json").write_text(json.dumps(comments))


@given("the token of the pull request is read-only")
def _(logs):
    (logs / "comments.json").unlink()


@when(P("the GitHub Action runs with {settings:q}"))
def _(world, logs, settings):
    env = {
        "PATH": f"{logs}{os.pathsep}{os.environ['PATH']}",
        "LOG_DIR": str(logs),
        "REAL_ADRKEEP": str(adrkeep_bin()),
        "REAL_PYTHON": shutil.which("python3"),
        "GITHUB_BASE_REF": "main",
        "GITHUB_REPOSITORY": "o/r",
        "GITHUB_SERVER_URL": "https://example.test",
        "ADRKEEP_PR_NUMBER": "7",
        "ADRKEEP_HEAD_SHA": "abc",
        "ADRKEEP_VERSION": "1.2.3",
    }
    env |= dict(setting.split("=", 1) for setting in split_args(settings))
    script = REPO_ROOT / "scripts" / "action.sh"
    world.run([str(script)], persona=None, exe=Path(shutil.which("bash")), env=env)


@then(P("the action ran {args:q}"))
def _(world, logs, args):
    assert logged(logs, "ran")[:1] == [args], f"{logged(logs, 'ran')}\n{world.last}"


@then(P("the action installed {package:q}"))
def _(world, logs, package):
    assert logged(logs, "installed") == [package], world.last


@then("the action installed nothing")
def _(logs):
    assert logged(logs, "installed") == []


@then(P("the action sent {request:q} listing {adr_id:q}"))
def _(world, logs, request, adr_id):
    sent = logged(logs, "sent")
    assert sent[:1] == [request] and len(sent) == 2, f"{sent}\n{world.last}"
    assert f"[{adr_id}](https://example.test/o/r/blob/abc/docs/adr/" in json.loads(sent[1])["body"], sent[1]
