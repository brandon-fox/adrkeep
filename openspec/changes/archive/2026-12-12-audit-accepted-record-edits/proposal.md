## Why

Flag in-place edits to accepted ADRs against --base. Bugs: #119.

## What Changes

- Accepted records are immutable against a base ref

## Impact

- Specs: `templates-and-audit`. No schema change.
- BDD: `lifecycle_bypass.feature`.
