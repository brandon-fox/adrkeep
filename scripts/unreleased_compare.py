#!/usr/bin/env python3
"""Print the lychee exclude pattern for the one compare link whose tag does not exist yet.

release-please writes `compare/vPREV...vNEXT` into CHANGELOG.md on the release PR, before the
merge creates `vNEXT`, so lychee would 404 on it. vNEXT is the version in
.release-please-manifest.json; when that tag is already in `git tag` (stdin), nothing is
printed and every compare link stays checked:

    git tag | python3 scripts/unreleased_compare.py
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

MANIFEST = Path(__file__).resolve().parents[1] / ".release-please-manifest.json"


def unreleased_pattern(version: str, tags: list[str]) -> str:
    """The exclude regex for compare links ending at v`version`, or "" if that tag exists."""
    tag = f"v{version}"
    if tag in {t.strip() for t in tags}:
        return ""
    return rf"^https://github\.com/brandon-fox/adrkeep/compare/[^/]+\.\.\.{re.escape(tag)}$"


def main() -> int:
    version = json.loads(MANIFEST.read_text(encoding="utf-8"))["."]
    pattern = unreleased_pattern(version, sys.stdin.read().split())
    if pattern:
        print(pattern)
    return 0


if __name__ == "__main__":
    sys.exit(main())
