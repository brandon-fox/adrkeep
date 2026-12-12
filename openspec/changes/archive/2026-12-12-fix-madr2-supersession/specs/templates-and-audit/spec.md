## ADDED Requirements

### Requirement: MADR 2 one-sided supersession
`ADR009` MUST NOT report asymmetry when the successor is a Format v1 record without a `Supersedes` back-link, matching pyadr; a Format v2 successor MUST still list the old record in `supersedes`.

#### Scenario: pyadr-style supersession passes
- **WHEN** v1 `0001` has `* Status: superseded by [ADR-0002](0002-new-way.md)` and v1 `0002` has no back-link
- **THEN** `adrkeep audit` and `pyadr check-adr-repo` exit `0`
