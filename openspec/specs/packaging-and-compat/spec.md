# Packaging and Compatibility Specification

## Purpose

Defines multi-call persona dispatch (`adrkeep`, `pyadr`, `git-adr`), hardened `git` CLI wrapping without `libgit2-sys`, drop-in `pyadr`/`git-adr` compatibility, and zero-dependency `maturin` Python wheel packaging (`ADR-0001`, `ADR-0004`).

## Requirements

### Requirement: Multi-call persona dispatch without bare adr collision

The `adrkeep` binary MUST resolve `InvocationPersona` (`adrkeep`, `pyadr`, or `git-adr`) from `ADRKEEP_INVOKED_AS` or `argv[0]` stem, while companion binaries `pyadr` and `git-adr` SHALL exec `adrkeep` directly (using Unix `CommandExt::arg0` without leaking `ADRKEEP_INVOKED_AS` into child git hooks) and MUST NOT install a bare `adr` binary.

#### Scenario: Companion binaries and hooks preserve clean environment
- **WHEN** `adrkeep`, `pyadr`, and `git-adr` binaries execute `capabilities --json` and git hooks run under `git-adr new`
- **THEN** `data.invoked_as` matches each binary and child git hooks observe `ADRKEEP_INVOKED_AS` unset

### Requirement: Hardened git CLI wrapper

All repository git operations SHALL invoke the system `git` binary via `std::process::Command` (`shell = false`), validate branch refs against option injection and path traversal (`validate_git_ref`), and separate paths with explicit `--` delimiters without `libgit2-sys` or `openssl-sys`.

#### Scenario: Unsafe git branch ref is rejected before spawning git
- **WHEN** `validate_git_ref` receives `"--upload-pack=evil"` or `"feat/../main"`
- **THEN** it returns an error without invoking `git`

### Requirement: Drop-in pyadr and git-adr workflow shims

`pyadr` and `git-adr` shims MUST honor `.adr` INI and MADR 2.1.2 records (`init` defaulting to Format v1 unless `.adr.toml` exists, `new`/`propose`, `accept`, `reject`, `deprecate`, `supersede`, `toc`, `check-adr-repo` permitting `XXXX-` drafts, `pre-merge-checks` enforcing `ADR006`, `commit`, and `helper`).

#### Scenario: pyadr accepts legacy MADR 2.1.2 draft while preserving format
- **WHEN** `pyadr accept` runs in a repo with `.adr` (`records-dir = doc/decisions`) and sole `XXXX-replace-pyadr.md`
- **THEN** it promotes `0002-replace-pyadr.md` in MADR 2.1.2 format and removes `XXXX-replace-pyadr.md`

### Requirement: Zero-dependency maturin Python wheels

The repository MUST build `#![forbid(unsafe_code)]` Rust packaged via `maturin` (`bindings = "bin"`) into `py3-none-<platform>.whl` wheels with `pyproject.toml` `dependencies = []`, zero `Requires-Dist` wheel metadata entries, and `< 5 MB` stripped binary size verified by `tests/wheel_smoke.py`.

#### Scenario: Built wheel metadata declares zero Python runtime dependencies
- **WHEN** `tests/wheel_smoke.py` inspects the built wheel `METADATA` and invokes `adrkeep`, `pyadr`, and `git-adr` in a clean Python 3.12+ venv
- **THEN** zero `Requires-Dist` entries exist and all three CLI entrypoints execute cleanly

### Requirement: pyadr global options are accepted

Every persona SHALL accept pyadr's cleo global options (`-n/--no-interaction`, `-q/--quiet`, `-v/--verbose` repeated, `--ansi`, `--no-ansi`) before or after the subcommand. `-n` MUST imply `--non-interactive`; the other options have no effect.

#### Scenario: pyadr global options do not break scripted commands
- **WHEN** `pyadr init -n`, `pyadr -q -vvv new "Use Postgres"`, `git-adr --no-ansi --ansi -v toc` and `pyadr check-adr-repo --no-interaction --quiet --verbose` run in a fresh repository
- **THEN** each exits 0 with the same effect as the command without those options

### Requirement: commit is scoped to literal ADR paths
`adrkeep commit` MUST refuse paths that are not plain relative paths (`./` allowed) under records_dir, pass paths to git as literal pathspecs, and commit only those paths, including both sides of a rename, leaving other staged changes staged. Lifecycle commands SHALL refuse `--commit` with `--no-stage`.

#### Scenario: Pathspec magic and pre-staged files
- **WHEN** `adrkeep commit propose ':(top)*'` runs, then `notes.txt` is staged and `adrkeep commit propose docs/adr/XXXX-scoped.md` runs
- **THEN** the first exits `2` with `INVALID_INPUT`; the second commits only the ADR and `notes.txt` stays staged

### Requirement: propose --branch finds the default branch
When `base_branch` is the unset default `main` and no `main` ref exists, `propose --branch` SHALL cut the ADR branch from `origin/HEAD` when its target exists, else the current branch. A configured (file, git config or `ADR_BASE_BRANCH`) `base_branch` MUST be used as given.

#### Scenario: master-only repository
- **WHEN** a repository whose only branch is `master` has no adrkeep base_branch config and `adrkeep propose "Use X" --branch` runs
- **THEN** it exits `0` on branch `adr/propose-use-x`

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

### Requirement: GitHub Action audits pull requests

The root `action.yml` SHALL install adrkeep in a private environment and run `audit --format github`. On a pull request it MUST compare with the base branch (`--pre-merge --base`, and `--changed-only` unless turned off) and MUST exit `2` with a hint when the base branch is not in the checkout. Inputs MUST reach the script as environment variables, never as shell text.

#### Scenario: Pull request
- **WHEN** a workflow uses the action on a pull request into `main` with full history
- **THEN** it runs `adrkeep audit --format github --pre-merge --base origin/main --changed-only`

### Requirement: GitHub Action keeps one decisions comment

With `comment: true` on a pull request, the action SHALL keep exactly one comment listing the active and do-not-follow decisions for the changed files, updating its own earlier comment. Record text MUST be shown as literal text. It MUST NOT touch a person's comment, and a refused write MUST be a warning that leaves the audit result alone.

#### Scenario: Second push
- **WHEN** the pull request already has the action's comment and a new commit changes which decisions apply
- **THEN** that comment is updated and no second one is posted
