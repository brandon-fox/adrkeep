#!/usr/bin/env python3
"""Fail when CHANGELOG.md links a commit of this repository that git history does not hold.

lychee skips these links (github.com answers them with random 503s, #107). This checks each
SHA against the commit list read from stdin, so it runs no subprocess and needs a
full-history checkout (fetch-depth: 0):

    git rev-list --all | python3 scripts/check_changelog_commits.py
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

_COMMIT_LINK = re.compile(r"https://github\.com/brandon-fox/adrkeep/commit/([0-9a-f]{7,40})\b")


def commit_shas(markdown: str) -> list[str]:
    """Unique commit SHAs linked from this repository, in first-seen order."""
    return list(dict.fromkeys(_COMMIT_LINK.findall(markdown)))


def missing_commits(shas: list[str], known: list[str]) -> list[str]:
    """SHAs (full or abbreviated) that are not a prefix of any commit in `known`."""
    known = [k.strip().lower() for k in known if k.strip()]
    return [sha for sha in shas if not any(k.startswith(sha) for k in known)]


CHANGELOG = Path(__file__).resolve().parents[1] / "CHANGELOG.md"


def check(markdown: str, known: list[str]) -> int:
    """Reports commit links in `markdown` missing from `known`; returns the exit code."""
    shas = commit_shas(markdown)
    if shas and not known:
        print("no commits on stdin; pipe in `git rev-list --all`", file=sys.stderr)
        return 2
    missing = missing_commits(shas, known)
    for sha in missing:
        print(f"CHANGELOG.md: commit {sha} is not in git history", file=sys.stderr)
    print(f"{len(shas) - len(missing)}/{len(shas)} commit links resolve in git history")
    return 1 if missing else 0


def main() -> int:
    return check(CHANGELOG.read_text(encoding="utf-8"), sys.stdin.read().split())


if __name__ == "__main__":
    sys.exit(main())
