#!/usr/bin/env python3
"""Fail when CHANGELOG.md links a commit of this repository that git history does not hold.

lychee skips these links (github.com answers them with random 503s, #107). This checks each
SHA against the commit list read from stdin, so it runs no subprocess and needs a
full-history checkout (fetch-depth: 0):

    git rev-list --all | python3 scripts/check_changelog_commits.py CHANGELOG.md
"""

from __future__ import annotations

import argparse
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


def main(argv: list[str] | None = None, stdin: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("changelog", nargs="?", default="CHANGELOG.md")
    args = parser.parse_args(argv)
    shas = commit_shas(Path(args.changelog).read_text(encoding="utf-8"))
    known = sys.stdin.read().split() if stdin is None else stdin
    if shas and not known:
        print("no commits on stdin; pipe in `git rev-list --all`", file=sys.stderr)
        return 2
    missing = missing_commits(shas, known)
    for sha in missing:
        print(f"{args.changelog}: commit {sha} is not in git history", file=sys.stderr)
    print(f"{len(shas) - len(missing)}/{len(shas)} commit links resolve in git history")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
