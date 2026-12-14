## ADDED Requirements

### Requirement: Context reports decision lineage
Each entry of `active_decisions` SHALL carry `supersedes`, the IDs it replaced (from either side of the supersession link), omitted when empty and kept when the entry is compacted for the token budget, so an agent sees what an active decision made obsolete.

#### Scenario: Context shows what an active decision replaced
- **WHEN** accepted `0002` supersedes `0001` and `adrkeep context --json` runs
- **THEN** the `0002` entry of `data.active_decisions` has `supersedes` containing `0001`
