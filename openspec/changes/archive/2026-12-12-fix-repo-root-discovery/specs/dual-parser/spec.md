## ADDED Requirements

### Requirement: Repository root discovery
Without `--repo-root`, adrkeep SHALL use the nearest directory from the current one up to the git top-level that holds `.adr.toml`, `.adr`, or a `pyproject.toml` with `[tool.adr]`; else the git top-level; outside git, the current directory. An explicit `--repo-root` MUST win with no discovery.

#### Scenario: Command run from a subfolder uses the git top-level
- **WHEN** `adrkeep propose "From subdir"` runs in `src/m1` of a git repository initialized at its root
- **THEN** it writes `docs/adr/XXXX-from-subdir.md` at the root and nothing under `src/m1`
