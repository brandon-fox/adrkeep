## Why

Re-check records_dir containment right before each write. Bugs: #85.

## What Changes

- Write-time containment re-check

## Impact

- Specs: `dual-parser`. No schema change.
- BDD: `crates/adrkeep-core/src/lifecycle/mod.rs (unit test; a race is not reproducible from the CLI)`.
