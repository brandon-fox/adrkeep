## MODIFIED Requirements

### Requirement: Axiomatic init
`adrkeep init` in Format v2 MUST create exactly two accepted records, `0000` recording the decision to use ADRs and `0001` recording the chosen template with frontmatter `decides: template` and `template: <name>`, both free of placeholders and both passing `adrkeep audit --deny-warnings` for every built-in template.

#### Scenario: Fresh init lays down both axioms
- **WHEN** `adrkeep init --template madr-4 --json` runs in an empty directory
- **THEN** `0000-record-architecture-decisions.md` and `0001-use-madr-4-as-the-adr-template.md` exist with `status: accepted`, `0001` has `template: madr-4`, and `adrkeep audit --deny-warnings` exits `0`

#### Scenario: Init on an existing log never renumbers
- **WHEN** `adrkeep init` runs in a repository that already has records but no template ADR
- **THEN** no `0001` is written and the output names `propose --type template-decision` as the remedy

#### Scenario: pyadr persona writes a Format v1 log
- **WHEN** `pyadr init` runs in an empty directory
- **THEN** it writes `0000-record-architecture-decisions.md` in MADR 2.1.2 format, `template.md` and `index.md`, and no template ADR
