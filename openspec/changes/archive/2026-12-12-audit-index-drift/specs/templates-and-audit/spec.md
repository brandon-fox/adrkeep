## ADDED Requirements

### Requirement: Index drift is audited
When `<records_dir>/index.md` exists, audit MUST report warning `ADR012` if it differs from what `adrkeep index` would write (keeping the file's Mermaid choice, ignoring line-ending and trailing-whitespace differences). An `index.md` that exists but cannot be read as UTF-8 MUST also be reported as `ADR012`. Audit MUST skip the check when `index.md` is absent, when any record failed to parse, and under `--compat-pyadr`.

#### Scenario: Record added without index
- **WHEN** an accepted ADR is written by hand after `adrkeep index`
- **THEN** `adrkeep audit --pre-merge --deny-warnings` exits `1` with `ADR012`, and exits `0` after `adrkeep index`

#### Scenario: No index file
- **WHEN** `records_dir` has no `index.md`
- **THEN** audit reports no `ADR012`
