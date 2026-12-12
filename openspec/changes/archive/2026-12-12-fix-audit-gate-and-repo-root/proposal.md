## Why

Three v0.1.1 bugs make the audit gate or the repository root lie: a sequential `propose` creates a record that `audit` rejects (#146), a missing `records_dir` passes the gate while checking nothing (#104), and running from a subfolder treats it as the repository root and writes a stray records directory (#105).

## What Changes

- `ADR002` no longer flags a numbered `proposed` record when `id_strategy = sequential`; `ADR006` still blocks it under `--pre-merge`.
- `audit` fails with `CONFIG_ERROR` (exit `2`) when `records_dir` is not a directory. `--compat-pyadr` (and the `pyadr` persona) keeps pyadr 0.19.0's pass, verified against pyadr 0.19.0.
- Without `--repo-root`, the root is the current directory when it holds `.adr.toml` or `.adr`, else the git top-level, else the current directory.

## Impact

- Specs: `templates-and-audit`, `dual-parser`. No schema change (`CONFIG_ERROR` already exists).
- BDD: `tests/features/audit_and_root_fixes.feature`; `m2_lifecycle_workflows.feature` format scenario now starts from an initialized repository.
