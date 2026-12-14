## Why

Supersession-aware context is a candidate differentiator for agents: `do_not_follow` already names a superseded record's successor, but an active decision did not say what it replaced. Part of #99.

## What Changes

- `active_decisions[].supersedes`: IDs the decision replaced, from the lineage graph (both sides of the link). Additive optional field.

## Impact

- Specs: `agent-context-mcp`. Schema: `context-bundle` gains optional `supersedes`.
- BDD: context scenario in `tests/features/lineage_graph.feature`.
