## Why

Numbered H1s, non-Latin titles and helper files in records_dir. Bugs: #148, #149, #145.

## What Changes

- Non-Latin titles transliterate
- Helper files are not records
- Slug drift ignores numbered H1 prefixes

## Impact

- Specs: `dual-parser`, `templates-and-audit`. No schema change.
- BDD: `tests/features/slug_and_discovery_fixes.feature`.
