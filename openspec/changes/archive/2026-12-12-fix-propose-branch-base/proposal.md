## Why

Propose --branch uses the real default branch when main is absent. Bugs: #57.

## What Changes

- propose --branch finds the default branch

## Impact

- Specs: `packaging-and-compat`. No schema change.
- BDD: `tests/features/propose_branch_base.feature`.
