## ADDED Requirements

### Requirement: ADR002 honors the sequential id strategy
`adrkeep audit` MUST NOT report `ADR002` for a numbered record with status `proposed` when `id_strategy = sequential`, since `propose` assigns the number there; `--pre-merge` SHALL still report `ADR006` for it.

#### Scenario: Sequential proposal passes audit but not the merge gate
- **WHEN** `id_strategy = sequential` and `adrkeep propose "Seq one"` creates `0001-seq-one.md`
- **THEN** `adrkeep audit` exits `0` and `adrkeep audit --pre-merge` exits `1` with `ADR006`

### Requirement: Audit refuses a missing records directory
`adrkeep audit` MUST fail with `CONFIG_ERROR` (exit `2`) naming the path when the effective `records_dir` is not a directory. `--compat-pyadr` SHALL keep pyadr 0.19.0's pass with zero records. An existing empty directory MUST still pass.

#### Scenario: Missing records directory fails the gate
- **WHEN** `.adr.toml` sets `records_dir = "docs/adr"`, the folder does not exist, and `adrkeep audit --pre-merge --format json` runs
- **THEN** it exits `2` with diagnostic `CONFIG_ERROR`, while `adrkeep audit --compat-pyadr` exits `0`
