## ADDED Requirements

### Requirement: affects globs see dot-directories
`ADR010` and `ADR011` scanning MUST include dot-files and dot-directories (such as `.github/`) that are not ignored by `.gitignore`, skipping only `.git`.

#### Scenario: Workflow file under .github
- **WHEN** an accepted ADR has `affects: [".github/workflows/ci.yml"]` and the file exists
- **THEN** `adrkeep audit --deny-warnings` exits `0` with no `ADR010`
