## ADDED Requirements

### Requirement: commit is scoped to literal ADR paths
`adrkeep commit` MUST refuse paths that are not plain relative paths (`./` allowed) under records_dir, pass paths to git as literal pathspecs, and commit only those paths, including both sides of a rename, leaving other staged changes staged. Lifecycle commands SHALL refuse `--commit` with `--no-stage`.

#### Scenario: Pathspec magic and pre-staged files
- **WHEN** `adrkeep commit propose ':(top)*'` runs, then `notes.txt` is staged and `adrkeep commit propose docs/adr/XXXX-scoped.md` runs
- **THEN** the first exits `2` with `INVALID_INPUT`; the second commits only the ADR and `notes.txt` stays staged
