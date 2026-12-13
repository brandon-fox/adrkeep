## MODIFIED Requirements

### Requirement: Three-tier sandboxed minijinja archetypes

Template resolution MUST run in an isolated `minijinja::Environment` with `set_fuel(Some(50_000))`, no filesystem loader, and zero runtime network calls across Tier 1 `<records_dir>/.templates/<name>/`, Tier 2 `$XDG_CACHE_HOME/adrkeep/packs/` or local org pack, and Tier 3 built-ins (`default`, `legacy-madr2`, `madr-2`, `madr-3`, `madr-4`, `madr-4-minimal`).

#### Scenario: Repo-local template overrides built-in archetype
- **WHEN** `docs/adr/.templates/custom-rfc/template.md.j2` and `schema.yaml` exist
- **THEN** `adrkeep templates list --json` reports `custom-rfc` with `tier = "repo_local"` and `adrkeep propose --type custom-rfc` renders it
