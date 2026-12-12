## Why

Keep file modes, refuse read-only files, serialize ID allocation. Bugs: #75, #76.

## What Changes

- Writes keep file modes
- ID allocation is serialized

## Impact

- Specs: `dual-parser`. No schema change.
- BDD: `tests/features/write_modes_and_locking.feature`.
