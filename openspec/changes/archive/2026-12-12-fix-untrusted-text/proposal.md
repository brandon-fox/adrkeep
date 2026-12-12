## Why

Reject control characters, print ADR text inert, refuse unknown MCP arguments. Bugs: #73.

## What Changes

- Untrusted text stays inert
- Unknown tool arguments are rejected

## Impact

- Specs: `dual-parser`, `agent-context-mcp`. No schema change.
- BDD: `tests/features/untrusted_text.feature`.
