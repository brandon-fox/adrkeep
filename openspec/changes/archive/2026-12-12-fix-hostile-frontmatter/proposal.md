## Why

Refuse oversized or deeply nested YAML frontmatter. Bugs: #74.

## What Changes

- Frontmatter size and depth limits

## Impact

- Specs: `dual-parser`. No schema change.
- BDD: `tests/features/hostile_frontmatter.feature`.
