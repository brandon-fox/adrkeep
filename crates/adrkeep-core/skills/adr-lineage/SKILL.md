---
name: adr-lineage
description: Use when someone asks why the code is the way it is, which decision governs a file, what replaced a decision, or what was decided at an earlier date, in a repo with Architecture Decision Records. Walks the links between decisions instead of reading every record.
---

# ADR lineage (`adrkeep`)

1. Start from what you were given. For files, run `adrkeep context <paths...> --json` (MCP: `adr_context_for_paths`). For a decision, run `adrkeep graph <id> --json` (MCP: `adr_graph`).
2. For each decision that context returned, run `adrkeep graph <id> --json`. An edge reads `from` relation `to`: `0007 supersedes 0003` means 0007 replaced 0003, and `0009 amends 0002` means both are in force and 0009 wins where they differ.
3. Read the full text only of the records on that chain: `adrkeep inspect <id> --json`.
4. For a question about the past, add `--as-of <YYYY-MM-DD or git ref>` to `adrkeep context`. It returns the decisions as they were recorded then, and `as_of_commit`. `graph` and `inspect` only know today, so read the text of a past record with `git show <as_of_commit>:<path>`, and use `graph` only to say what changed since.
5. Answer with the decision in force first, then the chain that led to it: number, title, status, and the reason for each change in the record's own words. Cite each file. If no record explains it, say so; do not guess a reason.
