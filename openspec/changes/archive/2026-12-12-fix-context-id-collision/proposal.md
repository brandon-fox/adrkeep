## Why

Context fails on colliding ADR IDs instead of answering partially. Bugs: #106.

## What Changes

- Context refuses colliding IDs

## Impact

- Specs: `agent-context-mcp`. No schema change.
- BDD: `tests/features/context_id_collision.feature`.
