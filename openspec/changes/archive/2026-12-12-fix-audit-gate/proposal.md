## Why

Honest audit gate for sequential ids and a missing records_dir. Bugs: #146, #104.

## What Changes

- ADR002 honors the sequential id strategy
- Audit refuses a missing records directory

## Impact

- Specs: `templates-and-audit`. No schema change.
- BDD: `tests/features/audit_gate_fixes.feature`.
