## ADDED Requirements

### Requirement: propose --branch finds the default branch
When `base_branch` is the unset default `main` and no `main` ref exists, `propose --branch` SHALL cut the ADR branch from `origin/HEAD`, else the current branch. A configured `base_branch` MUST be used as given.

#### Scenario: master-only repository
- **WHEN** a repository whose only branch is `master` has no adrkeep base_branch config and `adrkeep propose "Use X" --branch` runs
- **THEN** it exits `0` on branch `adr/propose-use-x`
