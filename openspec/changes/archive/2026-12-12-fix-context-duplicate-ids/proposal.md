## Why

`context` silently dropped one record of each pair sharing a numeric ID, so an agent could get a clean-looking bundle missing a `do_not_follow` guardrail. Bug: #106.

## What Changes

- `context` and `adr_context_for_paths` fail with `ADR001` naming every colliding file and return no bundle.
- The `ADR001` hint (audit and context) says to rename by hand and fix `supersedes` / `superseded_by` / `relates_to` references, since there is no renumber command.

## Impact

- Specs: `agent-context-mcp`. No schema change (existing envelope and diagnostic).
- BDD: `tests/features/context_duplicate_ids.feature`.
