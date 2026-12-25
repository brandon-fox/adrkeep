"""The command sessions behind the pyadr golden fixtures (issue #65).

`tests/fixtures/pyadr-golden/<session>.json` holds what real pyadr 0.19.0 did for each command
below. The feature `pyadr_golden.feature` replays the same commands with adrkeep and compares.
pyadr is unmaintained, so CI never installs it. To record again (only if pyadr releases):

    python3.11 -m venv .venv-pyadr && .venv-pyadr/bin/pip install pyadr==0.19.0
    python tests/bdd/pyadr_sessions.py .venv-pyadr/bin
"""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"
GOLDEN = FIXTURES / "pyadr-golden"
GIT = shutil.which("git") or "git"

# `edit`, `rm` and `git` lines are setup between commands.
SESSIONS: dict[str, list[str]] = {
    "existing-repo": [
        "pyadr check-adr-repo",
        "pyadr config records-dir",
        "pyadr config --list",
        "pyadr new Use Kafka für Events",
        "pyadr helper slug doc/decisions/XXXX-use-kafka-fur-events.md",
        "pyadr helper lowercase doc/decisions/XXXX-use-kafka-fur-events.md",
        "pyadr accept doc/decisions/XXXX-use-kafka-fur-events.md --toc",
        "pyadr propose Use Rabbit",
        "pyadr reject doc/decisions/XXXX-use-rabbit.md -t",
        "pyadr toc",
        "pyadr check-adr-repo --no-proposed",
        "pyadr check-adr-repo -p",
        "pyadr config records-dir doc/adr",
        "pyadr config -l",
        "pyadr config --unset records-dir",
        "pyadr config records-dir",
        "pyadr config no-such-setting",
        "pyadr config no-such-setting value",
    ],
    "sync-filename": [
        "pyadr new Use Kafka",
        "edit doc/decisions/XXXX-use-kafka.md Use Kafka|Use Redpanda",
        "pyadr helper sync-filename doc/decisions/XXXX-use-kafka.md",
        "pyadr helper sync-filename doc/decisions/XXXX-use-redpanda.md",
        "pyadr accept doc/decisions/XXXX-no-such-file.md",
    ],
    "init-force": [
        "pyadr new Throwaway",
        "pyadr init --force",
    ],
    "git-workflow": [
        "git-adr helper commit-message doc/decisions/0001-use-markdown-architectural-decision-records.md",
        "git-adr new Use Valkey",
        "git-adr helper commit-message doc/decisions/XXXX-use-valkey.md",
        "git-adr helper branch-title doc/decisions/XXXX-use-valkey.md",
        "git-adr helper slug doc/decisions/XXXX-use-valkey.md",
        "git-adr helper lowercase doc/decisions/XXXX-use-valkey.md",
        "git-adr pre-merge-checks",
        "git-adr commit doc/decisions/XXXX-use-valkey.md",
        "git-adr accept doc/decisions/XXXX-use-valkey.md --toc --commit",
        "git-adr helper commit-message doc/decisions/0002-use-valkey.md",
        "git-adr helper branch-title doc/decisions/0002-use-valkey.md",
        "git-adr pre-merge-checks",
        "edit doc/decisions/0002-use-valkey.md Status: accepted|Status: deprecated",
        "git-adr helper branch-title doc/decisions/0002-use-valkey.md",
        "git-adr helper commit-message doc/decisions/0002-use-valkey.md",
        "git-adr commit doc/decisions/no-such-file.md",
        "git commit -q -a -m deprecate",
        "git-adr new Use Memcached",
        "git-adr commit doc/decisions/XXXX-use-memcached.md",
        "git-adr reject doc/decisions/XXXX-use-memcached.md -c",
        "git-adr config adr-only-repo true",
        "git-adr config adr-only-repo",
        "git-adr config --list",
        "git-adr helper commit-message doc/decisions/0002-use-memcached.md",
        "git-adr config -u adr-only-repo",
        "git-adr config -l",
        "git-adr helper commit-message doc/decisions/0002-use-memcached.md",
    ],
    "git-init": [
        "rm doc",
        "git commit -q -a -m empty",
        "git-adr init",
    ],
}

# Commands whose stdout is meant for scripts. Everything else prints log lines nobody parses.
CAPTURED = re.compile(r"helper (?!sync-filename)|config (?!--unset|-u|\S+ \S)")


def session_repo(path: Path) -> None:
    """A git repository on `main` whose only commit holds the pyadr fixture repository."""
    shutil.copytree(FIXTURES / "pyadr-repo", path, dirs_exist_ok=True)
    for args in (
        ["init", "-q", "-b", "main"],
        ["config", "user.name", "adrkeep tests"],
        ["config", "user.email", "tests@example.invalid"],
        ["config", "core.autocrlf", "false"],
        ["add", "-A"],
        ["commit", "-q", "-m", "fixture"],
    ):
        git(path, *args)


def git(repo: Path, *args: str) -> str:
    proc = subprocess.run([GIT, *args], cwd=repo, capture_output=True, text=True, check=True)
    return proc.stdout.strip()


def without_date(text: str) -> str:
    return re.sub(r"(\* Date: ).*", r"\1<date>", text)


def snapshot(repo: Path) -> dict:
    """What a command left behind: each record's text with dates normalized, `.adr`, and git."""
    files = {}
    for path in sorted(repo.rglob("*")):
        rel = path.relative_to(repo).as_posix()
        if path.is_file() and not rel.startswith(".git/"):
            files[rel] = without_date(path.read_text(encoding="utf-8"))
    return {
        "files": files,
        "branch": git(repo, "branch", "--show-current"),
        "commit": git(repo, "log", "-1", "--format=%s"),
        "committed": sorted(
            git(repo, "show", "--no-renames", "--name-only", "--format=", "HEAD").splitlines()
        ),
    }


def play(repo: Path, line: str, run) -> dict | None:
    """Run one session line. `run(name, args)` executes pyadr or git-adr and returns
    (exit code, stdout); setup lines (`edit`, `rm`, `git`) return None."""
    verb, *args = line.split(" ")
    if verb == "edit":
        old, new = " ".join(args[1:]).split("|")
        target = repo / args[0]
        target.write_bytes(target.read_bytes().replace(old.encode(), new.encode()))
        return None
    if verb == "rm":
        shutil.rmtree(repo / args[0])
        return None
    if verb == "git":
        git(repo, *args)
        return None
    code, stdout = run(verb, args)
    step = {"command": line, "ok": code == 0, **snapshot(repo)}
    if CAPTURED.search(line) and code == 0:
        step["stdout"] = stdout.splitlines()
    return step


def record(bin_dir: Path) -> None:
    for name, lines in SESSIONS.items():
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            session_repo(repo)

            def run(tool: str, args: list[str], cwd: Path = repo) -> tuple[int, str]:
                proc = subprocess.run(
                    [str(bin_dir / tool), *args], cwd=cwd, capture_output=True, text=True,
                    env={**os.environ, "NO_COLOR": "1"}, check=False,
                )
                return proc.returncode, proc.stdout

            steps = [step for line in lines if (step := play(repo, line, run))]
        # A file's text is written once and then only when a command changes it.
        previous: dict = {}
        for step in steps:
            step["files"], previous = (
                {rel: text for rel, text in step["files"].items() if previous.get(rel) != text}
                | {rel: None for rel in previous if rel not in step["files"]},
                step["files"],
            )
        out = GOLDEN / f"{name}.json"
        out.write_text(json.dumps(steps, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"{out.name}: {len(steps)} commands")


if __name__ == "__main__":
    record(Path(sys.argv[1]).resolve())
