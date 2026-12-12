## ADDED Requirements

### Requirement: Context refuses colliding IDs
`adrkeep context` and `adr_context_for_paths` MUST fail with `ADR001` (exit `1`) naming both files when two records share a numeric ID, instead of returning a bundle with one record silently dropped.

#### Scenario: Two records share 0001
- **WHEN** `0001-alpha.md` and `0001-gamma.md` are both present and `adrkeep context --json` runs
- **THEN** it exits `1` with diagnostic `ADR001` and `ok: false`
