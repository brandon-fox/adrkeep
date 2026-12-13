## MODIFIED Requirements

### Requirement: Schema, placeholder, TTL, and pre-merge rules

`adrkeep audit` MUST enforce `ADR004` (`schema.yaml` keys, `max_ttl_days` bound `I5`, required `##` headings), `ADR005` (placeholders outside code fences), `ADR007` (stale proposals), `ADR008` (expired `review_after`), and `ADR006` (`--pre-merge` rejection of `proposed`/`XXXX-*` drafts).

#### Scenario: Expired security waiver exceeding max_ttl_days reports ADR004 and ADR008
- **WHEN** a repo-local `waiver` archetype sets `max_ttl_days: 180` and requires `## Security Risk & Mitigations`, and `adrkeep audit --format json` checks a `waiver` record dated `2025-01-01` with `review_after: 2025-09-01` and no such heading
- **THEN** it exits `1` with findings `ADR004` (with `line_start > 1`) and `ADR008`
