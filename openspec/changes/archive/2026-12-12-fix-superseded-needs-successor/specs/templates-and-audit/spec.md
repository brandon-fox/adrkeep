## ADDED Requirements

### Requirement: Superseded records name their successor
`ADR009` MUST report an error when a record has status `superseded` and no `superseded_by`, except under `--compat-pyadr`.

#### Scenario: Hand-edited superseded status
- **WHEN** `0001` has `status: superseded` and no `superseded_by`
- **THEN** `adrkeep audit --pre-merge` exits `1` with `ADR009`

#### Scenario: Lifecycle supersede stays clean
- **WHEN** `adrkeep supersede 0001 0002` links two accepted records
- **THEN** `adrkeep audit --pre-merge --deny-warnings` exits `0`
