## ADDED Requirements

### Requirement: Decision impact
> **Tier:** experimental (ADR on lineage as data).

`adrkeep inspect <target> --impact [--json]` SHALL list each `affects:` glob with its matched file count and up to 50 files, and each citing source comment with its line, by the rules of audit `ADR010` / `ADR011`, matching `schemas/impact.schema.json`. A superseded decision SHALL name its first non-superseded successor in `governed_by`. Duplicate IDs MUST fail with `ADR001`.

#### Scenario: A decision shows its impact
- **WHEN** ADR `0002` affects `src/db/**`, two files match, `src/db/pool.rs` cites `ADR-0002` on line 1, and `adrkeep inspect 0002 --impact --json` runs
- **THEN** `data.globs` holds `src/db/**` with `matched_files` `2` and `data.citations` holds `src/db/pool.rs` line `1`

#### Scenario: Superseded decisions point forward
- **WHEN** `0001` is superseded by accepted `0002` and `adrkeep inspect 0001 --impact --json` runs
- **THEN** `data.governed_by.id` is `0002`

### Requirement: Impact never hides what it did not scan
`inspect --impact` SHALL scan citations whatever `scan_code_refs` says (that toggle governs audit only), and SHALL list in `unreadable` every path the walk could not read rather than report a silently partial result.

#### Scenario: Audit toggle does not hide citations
- **WHEN** `scan_code_refs = false` and a source comment cites `ADR-0002`
- **THEN** `adrkeep inspect 0002 --impact --json` still lists that citation
