## ADDED Requirements

### Requirement: Slug drift ignores numbered H1 prefixes
`ADR002` slug drift and `sync` MUST treat a filename slug as matching when it equals the title slug with or without a leading `ADR-NNNN:` or `N.` prefix, and `sync` SHALL rename toward the unprefixed slug.

#### Scenario: Prefixed H1 is not drift
- **WHEN** `0001-use-x.md` has `# ADR-0001: Use X` and `0002-use-y.md` has `# 2. Use Y`
- **THEN** `adrkeep audit` reports no `ADR002` and `adrkeep sync` renames nothing

### Requirement: MADR 2 one-sided supersession
`ADR009` MUST NOT report asymmetry when the successor is a Format v1 record without a `Supersedes` back-link, matching pyadr; a Format v2 successor MUST still list the old record in `supersedes`.

#### Scenario: pyadr-style supersession passes
- **WHEN** v1 `0001` has `* Status: superseded by [ADR-0002](0002-new-way.md)` and v1 `0002` has no back-link
- **THEN** `adrkeep audit` and `pyadr check-adr-repo` exit `0`
