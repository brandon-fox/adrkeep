---
name: adr-lifecycle
description: Use when asked to accept, reject, deprecate, supersede or replace an existing ADR (for example "deprecate ADR 3" or "replace ADR 2 with a new decision"). Picks the adrkeep command that changes the record's status and keeps the links between records.
---

# Change an ADR's status (`adrkeep`)

Run these only when the user explicitly asks for that change. A failing audit (such as `ADR006`, a proposed ADR on a protected branch) is never a reason to accept: leave the ADR proposed and report it.

| The user asks to | Run (`--json`, see `--help` for flags) | MCP |
| --- | --- | --- |
| approve a proposed ADR | `adrkeep accept <id>` | `adr_accept` |
| turn down a proposed ADR | `adrkeep reject <id>` | `adr_reject` |
| retire an accepted ADR with no replacement | `adrkeep deprecate <id>` | `adr_deprecate` |
| replace an accepted ADR with a new decision | `adrkeep supersede <old> <new>` | `adr_supersede` |

- **Replace** means supersede, never deprecate plus a new record: `supersede` writes `superseded_by` on the old record and `supersedes` on the new one. It stages both files, then saves them one after the other, so a failure in between can leave only the old record changed, which `adrkeep audit` reports as an asymmetric or broken supersession link. If that happens, stop and tell the user which records changed; do not repair the links or restore files yourself. If the replacement does not exist yet, draft it first (the `adr-propose` skill), show it to the user, and run `supersede` only after they approve the draft; `supersede` can then accept the proposed replacement in the same step.
- Never edit an accepted ADR in place, never hand-edit `status`, links or `index.md`. Regenerate the index with `adrkeep index`.
- Afterwards run `adrkeep audit --pre-merge --format json` and report the new status of every record you changed.
