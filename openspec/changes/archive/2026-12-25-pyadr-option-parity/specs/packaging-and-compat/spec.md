## ADDED Requirements

### Requirement: Recorded pyadr sessions replay identically

Every `pyadr` 0.19.0 and `git-adr` command and option SHALL work under the matching shim name. For the sessions recorded in `tests/fixtures/pyadr-golden/`, success or failure, helper and `config` output, records on disk, `.adr` settings, branch, commit subject and committed files MUST match pyadr, apart from the differences listed in the migration guide.

#### Scenario: Replaying the git-workflow session
- **WHEN** the recorded `git-adr new`, `helper commit-message`, `commit`, `accept --toc --commit` and `config adr-only-repo true` run against the pyadr fixture repository
- **THEN** each leaves the recorded files, output and commit, such as `docs(adr): [accepted] 0002-use-valkey`

### Requirement: Erasing records needs a pyadr name and a safe target

`init --force` MUST erase only `records_dir`, only when run as `pyadr` or `git-adr`, and only after its other options are valid. It SHALL refuse with exit `2`, changing nothing, when `records_dir` is the repository root or is reached through a symbolic link. `git-adr init` SHALL refuse the same way when it would commit and branch `adr-init-repo` exists, and SHALL commit the records it erased as deletions.

#### Scenario: Native name and repository root are refused
- **WHEN** `adrkeep init --force` runs in a repository with records, or `pyadr init --force` runs with `records-dir = .`
- **THEN** each exits `2` with `INVALID_INPUT` and every file is still there

#### Scenario: Erased records leave the repository
- **WHEN** `git-adr init --force` runs in a repository with a committed record `0009`
- **THEN** the commit on `adr-init-repo` deletes `0009`, and running it again from `main` exits `2` and erases nothing
