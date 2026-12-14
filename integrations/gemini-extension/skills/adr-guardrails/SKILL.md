---
name: adr-guardrails
description: Use before editing code in a repo with Architecture Decision Records (docs/adr or an .adr.toml), and when unsure whether a change is allowed. Finds the accepted decisions that govern the files you touch and the obsolete ones you must not follow.
---

# ADR guardrails (`adrkeep`)

1. Once per session, run `adrkeep capabilities --json` to learn the commands, audit rules and records directory. For any flag, read `adrkeep <command> --help`; do not guess.
2. Before editing, run `adrkeep context <paths...> --json` with the files you intend to change (MCP: `adr_context_for_paths`). On a branch, add `--diff <base>` to include what the branch already changed; `--diff` alone sees only changed files and misses decisions on files you have not touched yet.
3. Follow every record in `active_decisions`.
4. Treat every record in `do_not_follow` (rejected, deprecated or superseded) as a hard limit: never apply it, even when it looks relevant.
5. If the change you are asked to make contradicts an accepted decision, stop before editing. Tell the user which ADR it contradicts and offer to draft a replacement decision (the `adr-propose` skill).
6. Run every `adrkeep` command with `--json` or `--non-interactive` so it never opens an editor.
