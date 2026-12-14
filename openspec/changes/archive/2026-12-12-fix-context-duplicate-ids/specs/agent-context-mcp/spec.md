## ADDED Requirements

### Requirement: Context fails closed on duplicate IDs
`adrkeep context` and the `adr_context_for_paths` MCP tool MUST fail with `ADR001` (exit `1`) and return no bundle when two or more records share a numeric ID, naming every colliding file, so an agent never receives a partial set of decisions or guardrails.

#### Scenario: Colliding IDs block the bundle
- **WHEN** `0001-alpha.md` and `0001-gamma.md` both exist and `adrkeep context --json` runs
- **THEN** it exits `1` with diagnostic `ADR001` naming both files and `ok` is `false`
