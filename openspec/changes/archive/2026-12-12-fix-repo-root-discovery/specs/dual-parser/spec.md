## ADDED Requirements

### Requirement: Repository root discovery
Without `--repo-root`, adrkeep SHALL use the current directory when it holds `.adr.toml` or `.adr`, else the top-level of the enclosing git work tree, else the current directory. An explicit `--repo-root` MUST win with no discovery.

#### Scenario: Command run from a subfolder uses the git top-level
- **WHEN** `adrkeep propose "From subdir"` runs in `src/m1` of a git repository initialized at its root
- **THEN** it writes `docs/adr/XXXX-from-subdir.md` at the root and nothing under `src/m1`
