---
name: adr-review
description: Use before opening or updating a pull request in a repo with ADRs, or when an adrkeep audit or ADR check fails in CI. Runs the pre-merge audit and fixes each finding from its remediation hint.
---

# Review ADRs before merge (`adrkeep`)

1. Run `adrkeep audit --pre-merge --format json`. The rules are listed in `adrkeep capabilities --json` (`audit_rules`).
2. For each entry in `data.findings`, read its `rule_id`, `message` and `remediation_hint`, and fix the cause the hint names. For filename and title drift, repair the one record with `adrkeep helper sync-filename <file>`; `adrkeep audit --fix` renames every drifted record in the repository, so use it only when the user wants that. `adrkeep index` regenerates the index.
3. Fix only what is yours to fix. Status changes (accept, reject, deprecate, supersede) need the user's explicit ask (the `adr-lifecycle` skill); a proposed ADR blocked by `ADR006` stays proposed and is reported.
4. Re-run the audit until it passes, or report each finding you left and why.
