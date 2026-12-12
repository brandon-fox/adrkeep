## MODIFIED Requirements

### Requirement: Three-tier sandboxed minijinja archetypes

Template resolution MUST run in an isolated `minijinja::Environment` with `set_fuel(Some(50_000))`, no filesystem loader, and zero runtime network calls across Tier 1 `<records_dir>/.templates/<name>/`, Tier 2 `$XDG_CACHE_HOME/adrkeep/packs/` or local org pack, and Tier 3 built-ins (`default`, `legacy-madr2`).

#### Scenario: Repo-local template overrides built-in archetype
- **WHEN** `docs/adr/.templates/custom-rfc/template.md.j2` and `schema.yaml` exist
- **THEN** `adrkeep templates list --json` reports `custom-rfc` with `tier = "repo_local"` and `adrkeep propose --type custom-rfc` renders it

### Requirement: Schema, placeholder, TTL, and pre-merge rules

`adrkeep audit` MUST enforce `ADR004` (`schema.yaml` keys, `max_ttl_days` bound `I5`, required `##` headings), `ADR005` (placeholders outside code fences), `ADR007` (stale proposals), `ADR008` (expired `review_after`), and `ADR006` (`--pre-merge` rejection of `proposed`/`XXXX-*` drafts).

#### Scenario: Expired security waiver exceeding max_ttl_days reports ADR004 and ADR008
- **WHEN** a repo-local `waiver` archetype sets `max_ttl_days: 180` and requires `## Security Risk & Mitigations`, and `adrkeep audit --format json` checks a `waiver` record dated `2025-01-01` with `review_after: 2025-09-01` and no such heading
- **THEN** it exits `1` with findings `ADR004` (with `line_start > 1`) and `ADR008`

### Requirement: Grandfathering watermarks and multi-format reporters

`enforce_strict_after_id` and `enforce_strict_after_date` MUST mark `ADR002` slug drift, `ADR004`, `ADR005`, and `ADR010` on older records as `is_grandfathered = true`; `adrkeep audit` SHALL support `--compat-pyadr`, `--deny-warnings`, and `--format text|json|github`, rejecting unknown formats with `INVALID_FORMAT` (exit `2`).

#### Scenario: Watermark suppresses strict rules on legacy records
- **WHEN** `.adr.toml` sets `enforce_strict_after_id = 45` with legacy `0010` missing headings and `0046` containing `TBD`
- **THEN** `adrkeep audit --format json` fails on `ADR005` for `0046` and emits zero active error findings for `0010`
