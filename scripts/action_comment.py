"""Writes the pull request comment of the GitHub Action: which decisions cover the change.

Reads `adrkeep context --json` on stdin and prints the comment as a GitHub API payload, or
nothing when there is nothing to say. Run by scripts/action.sh, which owns the marker.

Usage: MARKER=... python3 -I scripts/action_comment.py BLOB_URL [ID_OF_EARLIER_COMMENT]
"""

import json
import os
import re
import sys
from urllib.parse import quote


def plain(text):
    """Text from a pull request as literal Markdown: no HTML, links, formatting or mentions."""
    text = " ".join(str(text).split()).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    text = re.sub(r"([\\`*_{}\[\]()#+!|~])", r"\\\1", text)
    return text.replace("@", "@\u200b")


def comment_body(context, blob_url, marker):
    """The comment, or None when no decision covers the change."""

    def link(record):
        return f"[{plain(record['id'])}]({blob_url}/{quote(record['path'])})"

    def amended(record):
        ids = plain(", ".join(record.get("amended_by", [])))
        return f" (amended by {ids})" if ids else ""

    active = [f"- {link(r)} {plain(r['title'])}{amended(r)}" for r in context["active_decisions"]]
    obsolete = [f"- {link(r)} {plain(r['title'])}: {plain(r['notice'])}" for r in context["do_not_follow"]]
    if not active and not obsolete:
        return None
    parts = [marker, "### Decisions that cover this change"]
    parts += active or ["None in force."]
    if obsolete:
        parts += ["", "**No longer in force, do not follow**", *obsolete]
    if context.get("truncated"):
        parts += ["", "The list was cut to fit; run `adrkeep context --diff` for all of it."]
    return "\n".join(parts)


def main(argv, stdin, stdout, marker):
    blob_url, earlier = argv[0], argv[1:] and argv[1]
    body = comment_body(json.load(stdin)["data"], blob_url, marker)
    if body is None and earlier:
        body = f"{marker}\nNo recorded decision covers this change any more."
    if body is not None:
        json.dump({"body": body}, stdout)


if __name__ == "__main__":
    main(sys.argv[1:], sys.stdin, sys.stdout, os.environ["MARKER"])
