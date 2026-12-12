## ADDED Requirements

### Requirement: Frontmatter size and depth limits
Format v2 parsing MUST reject, with `ADR003` and before calling the YAML parser, frontmatter larger than 64 KiB or nesting `[`/`{` flow collections deeper than 64 levels (brackets in quoted or plain scalars and comments do not count), so one hostile file cannot stall discovery, audit, hooks or MCP.

#### Scenario: Deeply nested frontmatter
- **WHEN** `0002-deep.md` frontmatter nests flow sequences 100000 levels deep
- **THEN** `adrkeep audit` reports `ADR003` for it and exits `1` in well under a second
