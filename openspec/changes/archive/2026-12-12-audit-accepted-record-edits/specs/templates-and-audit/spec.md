## ADDED Requirements

### Requirement: Accepted records are immutable against a base ref
With `--base <rev>`, audit MUST report error `ADR013` when a record that is accepted, superseded or deprecated at the merge-base of `<rev>` and `HEAD` (matched by numeric ID) changed outside lifecycle metadata (frontmatter, MADR 2 header bullets) or was deleted. Records whose Format version changed are skipped. Without `--base`, or under `--compat-pyadr`, the rule MUST NOT run; an unresolvable `<rev>` MUST exit `2`.

#### Scenario: Accepted record deleted
- **WHEN** accepted `0001` is committed on `main` and deleted on a feature branch
- **THEN** `adrkeep audit --base main` reports `ADR013`

#### Scenario: Decision edited in place
- **WHEN** accepted `0001` is committed on `main` and its Decision text changes on a feature branch
- **THEN** `adrkeep audit --pre-merge --base main` exits `1` with `ADR013`, and the same audit without `--base` exits `0`

#### Scenario: Lifecycle supersede
- **WHEN** `adrkeep supersede 0001 0002` runs on the feature branch
- **THEN** `adrkeep audit --pre-merge --deny-warnings --base main` exits `0`

#### Scenario: Unknown base
- **WHEN** `--base no-such-branch` is passed
- **THEN** audit exits `2`
