## ADDED Requirements

### Requirement: Write-time containment re-check
Every lifecycle write MUST re-resolve the target's parent directory immediately before writing and refuse with `PATH_TRAVERSAL` (exit `2`) when it no longer sits inside the canonical repository root, narrowing the window after config validation to the write itself.

#### Scenario: records_dir swapped for a symlink
- **WHEN** `docs` is replaced by a symlink to an outside directory after config loads and `propose` runs
- **THEN** it exits `2` and writes no ADR outside the repository
