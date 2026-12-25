"""The command sessions behind the pyadr golden fixtures (issue #65).

`tests/fixtures/pyadr-golden/<session>.json` holds what real pyadr 0.19.0 did for each command
below. The feature `pyadr_golden.feature` replays the same commands with adrkeep and compares.
pyadr is unmaintained, so CI never installs it. To record again (only if pyadr releases):

    python3.11 -m venv .venv-pyadr && .venv-pyadr/bin/pip install pyadr==0.19.0
    python tests/bdd/pyadr_sessions.py .venv-pyadr/bin
"""

from __future__ import annotations

import json
import re
import shutil
import sys
from pathlib import Path

from support import EXE_SUFFIX, World

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"
GOLDEN = FIXTURES / "pyadr-golden"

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


def session_repo(world: World) -> None:
    """A git repository on `main` whose only commit holds the pyadr fixture repository."""
    shutil.copytree(FIXTURES / "pyadr-repo", world.fresh_repo(), dirs_exist_ok=True)
    for args in (
        ["init", "-q", "-b", "main"],
        ["config", "user.name", "adrkeep tests"],
        ["config", "user.email", "tests@example.invalid"],
        ["config", "core.autocrlf", "false"],
        ["add", "-A"],
        ["commit", "-q", "-m", "fixture"],
    ):
        world.git(*args)


def without_date(text: str) -> str:
    return re.sub(r"(\* Date: ).*", r"\1<date>", text)


def snapshot(world: World) -> dict:
    """What a command left behind: each record's text with dates normalized, `.adr`, and git."""
    files = {}
    repo = world.repo
    for path in sorted(repo.rglob("*")):
        rel = path.relative_to(repo).as_posix()
        if path.is_file() and not rel.startswith(".git/"):
            files[rel] = without_date(path.read_text(encoding="utf-8"))
    return {
        "files": files,
        "branch": world.git("branch", "--show-current"),
        "commit": world.git("log", "-1", "--format=%s"),
        "committed": sorted(
            world.git("show", "--no-renames", "--name-only", "--format=", "HEAD").splitlines()
        ),
    }


def play(world: World, line: str, run) -> dict | None:
    """Run one session line. `run(name, args)` executes pyadr or git-adr and returns its
    result; setup lines (`edit`, `rm`, `git`) return None."""
    verb, *args = line.split(" ")
    if verb == "edit":
        old, new = " ".join(args[1:]).split("|")
        target = world.repo / args[0]
        target.write_bytes(target.read_bytes().replace(old.encode(), new.encode()))
        return None
    if verb == "rm":
        shutil.rmtree(world.repo / args[0])
        return None
    if verb == "git":
        world.git(*args)
        return None
    result = run(verb, args)
    step = {"command": line, "ok": result.exit_code == 0, **snapshot(world)}
    if CAPTURED.search(line) and step["ok"]:
        step["stdout"] = result.stdout.splitlines()
    return step


def record(bin_dir: Path) -> None:
    world = World()

    def run(tool: str, args: list[str]):
        return world.run(args, persona=None, exe=bin_dir / f"{tool}{EXE_SUFFIX}")

    for name, lines in SESSIONS.items():
        session_repo(world)
        steps = [step for line in lines if (step := play(world, line, run))]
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
    world.cleanup()


if __name__ == "__main__":
    record(Path(sys.argv[1]).resolve())
