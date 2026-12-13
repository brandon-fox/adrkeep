## MODIFIED Requirements

### Requirement: Schema, placeholder, TTL, and pre-merge rules

> **v0.1 tier:** the rules are supported. The scenario below uses SARIF output and the `security-waiver` archetype, which are deferred, so it is non-normative for v0.1.

`adrkeep audit` MUST enforce `ADR004` (`schema.yaml` keys, `max_ttl_days` bound `I5`, required `##` headings), `ADR005` (placeholders outside code fences), `ADR007` (stale proposals), `ADR008` (expired `review_after`), and `ADR006` (`--pre-merge` rejection of `proposed`/`XXXX-*` drafts).

#### Scenario: Expired security waiver exceeding max_ttl_days reports ADR004 and ADR008
- **WHEN** `adrkeep audit --format sarif` checks a `security-waiver` dated `2025-01-01` with `review_after: 2025-09-01` and missing `Security Risk & Mitigations`
- **THEN** it exits `1` and emits SARIF v2.1.0 containing `ADR004` (with `startLine > 1`) and `ADR008`
