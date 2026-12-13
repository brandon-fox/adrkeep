## ADDED Requirements

### Requirement: Slug drift ignores numbered H1 prefixes
`ADR002` slug drift and `sync` MUST treat a filename slug as matching when it equals the title slug with or without a leading `ADR-NNNN:` or `N.` prefix, and `sync` SHALL rename toward the unprefixed slug.

#### Scenario: Prefixed H1 is not drift
- **WHEN** `0001-use-x.md` has `# ADR-0001: Use X` and `0002-use-y.md` has `# 2. Use Y`
- **THEN** `adrkeep audit` reports no `ADR002` and `adrkeep sync` renames nothing
