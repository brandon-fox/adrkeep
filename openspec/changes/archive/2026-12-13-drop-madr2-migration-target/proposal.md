## Why

`migrate` was removed under ADR-0008 (#71). The MADR 2.1.2 migration-target requirement, added by #172 while #71 was open, describes a command that no longer exists.

## What Changes

- Remove the "MADR 2.1.2 migration target" requirement. The `madr-2` archetype itself stays.

## Impact

- `templates-and-audit` spec, `tests/features/templates_madr.feature`.
