## Why

ADR010 sees affects globs under dot-directories. Bugs: #95.

## What Changes

- affects globs see dot-directories

## Impact

- Specs: `templates-and-audit`. No schema change.
- BDD: `tests/features/dot_dir_affects.feature`.
