#!/usr/bin/env python3
"""Fail when CHANGELOG.md links a commit of this repository that git history does not hold.

lychee skips these links (github.com answers them with random 503s, #107); this checks
each SHA with `git cat-file -e`, so it needs a full-history checkout (fetch-depth: 0).

Usage: check_changelog_commits.py [CHANGELOG.md] [--repo PATH]
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

_COMMIT_LINK = re.compile(r"https://github\.com/brandon-fox/adrkeep/commit/([0-9a-f]{7,40})\b")


def commit_shas(markdown: str) -> list[str]:
    """Unique commit SHAs linked from this repository, in first-seen order."""
    return list(dict.fromkeys(_COMMIT_LINK.findall(markdown)))


def missing_commits(shas: list[str], repo: Path) -> list[str]:
    missing = []
    for sha in shas:
        found = subprocess.run(
            ["git", "cat-file", "-e", f"{sha}^{{commit}}"], cwd=repo, capture_output=True, check=False
        )
        if found.returncode != 0:
            missing.append(sha)
    return missing


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("changelog", nargs="?", default="CHANGELOG.md")
    parser.add_argument("--repo", default=".")
    args = parser.parse_args(argv)
    shas = commit_shas(Path(args.changelog).read_text(encoding="utf-8"))
    missing = missing_commits(shas, Path(args.repo))
    for sha in missing:
        print(f"{args.changelog}: commit {sha} is not in git history", file=sys.stderr)
    print(f"{len(shas) - len(missing)}/{len(shas)} commit links resolve in git history")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
