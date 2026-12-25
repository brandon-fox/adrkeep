## ADDED Requirements

### Requirement: Audit can be limited to changed files

With `--base <rev> --changed-only`, audit SHALL leave out findings whose file has not changed since the merge-base of `<rev>` and `HEAD` (committed, staged, unstaged or untracked), and SHALL report how many it left out. `ADR001` and `ADR009` to `ADR014` findings MUST always stay, and nothing is left out when the branch changed the config or a template. `--changed-only` without `--base` or with `--fix` MUST exit `2`.

#### Scenario: Old findings do not block a new pull request
- **WHEN** a record on `main` has an empty Decision section, a branch adds a clean record, and `adrkeep audit --base main --changed-only --json` runs
- **THEN** it exits `0` with `data.unchanged_count` of `1`, and the same audit without `--changed-only` exits `1`

#### Scenario: A break in an unchanged record still fails
- **WHEN** the branch adds a record that reuses an ID of an unchanged record
- **THEN** the audit exits `1` with `ADR001`
