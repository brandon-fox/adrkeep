"""Replay recorded pyadr 0.19.0 sessions (`tests/bdd/pyadr_sessions.py`) with adrkeep.

Intended differences, each explained in docs/getting-started/migrating-from-pyadr.md
("Differences from pyadr worth knowing"). Everything not listed here has to match:

1. `git-adr pre-merge-checks` also fails on unfilled template text (ADR005). `DRAFT_GATES`.
2. New records use adrkeep's shorter template, so only their title and metadata are compared.
3. `init` writes one starting record, not two, and an index. `INIT_ONLY`.
4. `git-adr new` names its branch `adr/propose-<slug>`, not `adr-propose-<slug>` (ADR-0004).
5. `index.md` has its own layout and is refreshed by every command, drafts included. The
   records listed under each status are compared whenever pyadr writes the file.

`check-adr-repo` permitting `XXXX-` drafts and `init` accepting an existing directory are also
intended; `pyadr_compat.feature` covers them.
"""

import configparser
import json
import re

from pyadr_sessions import FIXTURES, GOLDEN, SESSIONS, play, session_repo, without_date
from pytest_bdd import given, parsers, then, when
from support import TYPES

DRAFT_GATES = {"git-adr pre-merge-checks"}
INDEX = "doc/decisions/index.md"
INIT_ONLY = {
    "doc/decisions/0001-use-markdown-architectural-decision-records.md",
    INDEX,
}


def P(text: str):
    return parsers.parse(text, extra_types=TYPES)


@given(P("the pyadr 0.19.0 recording of the {session:q} session"), target_fixture="recording")
def _(world, session):
    steps = json.loads((GOLDEN / f"{session}.json").read_text(encoding="utf-8"))
    commands = [line for line in SESSIONS[session] if line.startswith(("pyadr ", "git-adr "))]
    assert [step["command"] for step in steps] == commands, "recording is stale; record it again"
    session_repo(world.fresh_repo())
    return {"session": session, "pyadr": steps, "adrkeep": []}


@when("adrkeep replays the session")
def _(world, recording):
    def run(tool, args):
        res = world.run_as(tool, args)
        return res.exit_code, res.stdout

    for line in SESSIONS[recording["session"]]:
        step = play(world.repo, line, run)
        if step is not None:
            recording["adrkeep"].append(step | {"log": str(world.last)})


@then("every command succeeds or fails as pyadr did")
def _(recording):
    for ours, theirs in pairs(recording):
        if ours["command"] in DRAFT_GATES and theirs["ok"]:
            rules = set(re.findall(r"ADR\d{3}(?=\])", ours["log"]))
            assert rules <= {"ADR005"}, ours["log"]
            continue
        assert ours["ok"] == theirs["ok"], (
            f"{ours['command']}: pyadr ok={theirs['ok']}\n{ours['log']}"
        )


@then("helper and config output is identical")
def _(recording):
    for ours, theirs in pairs(recording):
        assert ours.get("stdout") == theirs.get("stdout"), ours["command"]


@then("the same records, index entries and settings are on disk after every command")
def _(recording):
    pyadr_files: dict = {}
    for ours, theirs in pairs(recording):
        pyadr_files |= theirs["files"]
        want = {rel: text for rel, text in pyadr_files.items() if text is not None}
        skip = set() if INDEX in theirs["files"] else {INDEX}
        if " init" in ours["command"]:
            skip = INIT_ONLY
        assert comparable(ours["files"], skip) == comparable(want, skip), ours["command"]


@then("git has the same branch, commit message and committed files after every command")
def _(recording):
    for ours, theirs in pairs(recording):
        assert ours["branch"].replace("adr/propose-", "adr-propose-") == theirs["branch"]
        assert ours["commit"] == theirs["commit"], ours["command"]
        skip = INIT_ONLY if " init" in ours["command"] else set()
        assert set(ours["committed"]) - skip == set(theirs["committed"]) - skip, ours["command"]


def pairs(recording):
    return zip(recording["adrkeep"], recording["pyadr"], strict=True)


def comparable(files: dict, skip: set) -> dict:
    """The part of each file that has to match, keyed by path."""
    return {rel: _comparable(rel, text) for rel, text in files.items() if rel not in skip}


def _comparable(rel: str, text: str):
    if rel == ".adr":
        ini = configparser.ConfigParser()
        ini.read_string(text)
        return {(section, *item) for section in ini.sections() for item in ini.items(section)}
    if rel.endswith("/index.md"):
        return listed_by_status(text)
    fixture = FIXTURES / "pyadr-repo" / rel
    if fixture.is_file() and text == without_date(fixture.read_text(encoding="utf-8")):
        return text  # a record that was already there: not one byte may change
    if rel.endswith("/template.md"):
        return "template"
    title = re.search(r"^# (.+)$", text, re.MULTILINE).group(1).casefold()
    status = re.search(r"^\* Status: (.+)$", text, re.MULTILINE).group(1)
    return title, status, "* Date: <date>" in text


def listed_by_status(index: str) -> dict:
    """`{"accepted": ["0000-x.md", ...], ...}`, leaving out statuses that list nothing."""
    listed: dict = {}
    status = ""
    for line in index.splitlines():
        if line.startswith("## "):
            status = line[3:].split()[0].casefold()
        elif link := re.search(r"\]\((?:\./)?([^)#]+\.md)\)", line):
            listed.setdefault(status, []).append(link.group(1))
    return listed
