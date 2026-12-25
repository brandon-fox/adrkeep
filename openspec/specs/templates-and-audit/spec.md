# Templates and Audit Engine Specification

## Purpose

> **v0.1 tier:** audits, `default` and `legacy-madr2` are supported; the other MADR archetypes are experimental; SARIF output, `security-waiver`, `data-contract`, `vendor-eval` and `rfc-lite` are deferred.

Provides 3-tier sandboxed `minijinja` archetype templates with declarative `schema.yaml` constraints and static repository auditing with grandfathering, auto-fix, and multi-format reporting.

## Requirements

### Requirement: Three-tier sandboxed minijinja archetypes

Template resolution MUST run in an isolated `minijinja::Environment` with `set_fuel(Some(50_000))`, no filesystem loader, and zero runtime network calls across Tier 1 `<records_dir>/.templates/<name>/`, Tier 2 `$XDG_CACHE_HOME/adrkeep/packs/` or local org pack, and Tier 3 built-ins (`default`, `legacy-madr2`, `security-waiver`, `data-contract`, `vendor-eval`, `rfc-lite`).

#### Scenario: Repo-local template overrides built-in archetype
- **WHEN** `docs/adr/.templates/custom-rfc/template.md.j2` and `schema.yaml` exist
- **THEN** `adrkeep templates list --json` reports `custom-rfc` with `tier = "repo_local"` and `adrkeep propose --type custom-rfc` renders it

### Requirement: Core structural and link audit rules

`adrkeep audit` MUST evaluate `ADR001` (duplicate 4-digit ID), `ADR002` (prefix/status mismatch and title-slug drift, repairable via `--fix`), `ADR003` (missing/invalid core metadata), and `ADR009` (broken, asymmetric, invalid-successor, or cyclic supersession links).

#### Scenario: Audit --fix renames drifted filename to match title slug
- **WHEN** `adrkeep audit --fix --format json` runs on `0001-wrong-slug.md` titled `# Use PostgreSQL Storage`
- **THEN** the file is renamed to `0001-use-postgresql-storage.md` and the command exits `0`

### Requirement: Schema, placeholder, TTL, and pre-merge rules

> **v0.1 tier:** the rules are supported. The scenario below uses SARIF output and the `security-waiver` archetype, which are deferred, so it is non-normative for v0.1.

`adrkeep audit` MUST enforce `ADR004` (`schema.yaml` keys, `max_ttl_days` bound `I5`, required `##` headings), `ADR005` (placeholders outside code fences), `ADR007` (stale proposals), `ADR008` (expired `review_after`), and `ADR006` (`--pre-merge` rejection of `proposed`/`XXXX-*` drafts).

#### Scenario: Expired security waiver exceeding max_ttl_days reports ADR004 and ADR008
- **WHEN** `adrkeep audit --format sarif` checks a `security-waiver` dated `2025-01-01` with `review_after: 2025-09-01` and missing `Security Risk & Mitigations`
- **THEN** it exits `1` and emits SARIF v2.1.0 containing `ADR004` (with `startLine > 1`) and `ADR008`

### Requirement: Repository scope and source citation scanning

`adrkeep audit` SHALL flag dead `affects:` globs matching zero non-ignored files (`ADR010`) and source-comment `ADR-NNNN` references to missing or non-accepted ADRs (`ADR011`), excluding `records_dir`, `openspec/`, `specs/`, `schemas/`, `tests/`, `README.md`, and `CHANGELOG.md` from `ADR011`.

#### Scenario: OpenSpec files do not trigger ADR011 stale citation warnings
- **WHEN** `openspec/specs/lifecycle-graph/spec.md` mentions a hypothetical `ADR-9999` in a bullet line and `adrkeep audit --deny-warnings --format json` runs
- **THEN** `ADR011` emits zero findings for `openspec/` and the audit exits `0`

### Requirement: Grandfathering watermarks and multi-format reporters

`enforce_strict_after_id` and `enforce_strict_after_date` MUST mark `ADR002` slug drift, `ADR004`, `ADR005`, and `ADR010` on older records as `is_grandfathered = true`; `adrkeep audit` SHALL support `--compat-pyadr`, `--deny-warnings`, and `--format text|json|sarif|github`, rejecting unknown formats with `INVALID_FORMAT` (exit `2`).

#### Scenario: Watermark suppresses strict rules on legacy records
- **WHEN** `.adr.toml` sets `enforce_strict_after_id = 45` with legacy `0010` missing headings and `0046` containing `TBD`
- **THEN** `adrkeep audit --format json` fails on `ADR005` for `0046` and emits zero active error findings for `0010`

### Requirement: MADR and pyadr built-in archetypes
The binary MUST embed `madr-2` (MADR 2.1.2 full), `madr-3` (MADR 3.0.0), `madr-4` and `madr-4-minimal` (MADR 4.0.0) alongside `legacy-madr2` (pyadr 0.19 template), each with a `schema.yaml` whose `required_sections` match that MADR version's headings and whose `forbid_placeholders` include the version's unfilled `{...}` tokens.

#### Scenario: MADR 4 minimal renders and passes its own audit
- **WHEN** `adrkeep propose --type madr-4-minimal` is filled with real context, options, outcome and accepted
- **THEN** `adrkeep audit --deny-warnings` exits `0` and the record's `archetype` is `madr-4-minimal`

#### Scenario: Unfilled MADR 4 placeholder is rejected
- **WHEN** an accepted `madr-4` record still contains `{short title, representative of solved problem and found solution}`
- **THEN** `adrkeep audit` reports `ADR005` and exits `1`

### Requirement: Configurable project template
`default_archetype` in `.adr.toml` SHALL be the project's template, and `adrkeep init --template <name>` MUST set it, rejecting an unknown name with `UNKNOWN_TEMPLATE` (exit `2`) before writing any file.

#### Scenario: Init with a chosen template
- **WHEN** `adrkeep init --template madr-4-minimal --json` runs in an empty directory
- **THEN** `.adr.toml` contains `default_archetype = "madr-4-minimal"` and `adrkeep templates list --json` marks it `active: true`

#### Scenario: Unknown template fails before any write
- **WHEN** `adrkeep init --template nope` runs in an empty directory
- **THEN** it exits `2` with `UNKNOWN_TEMPLATE` and creates no files

### Requirement: MADR 2.1.2 migration target
`adrkeep migrate` MUST assign v1 records written in MADR 2.1.2 (`## Decision Outcome` with `### Positive Consequences`) the `madr-2` archetype so ADR004 does not fire on the migrated repository.

#### Scenario: Migrating MADR 2.1.2 records stays audit-clean
- **WHEN** `adrkeep migrate --all` runs on a repository of MADR 2.1.2 records that audited clean before
- **THEN** `adrkeep audit --deny-warnings` reports zero `ADR004` findings

### Requirement: ADR002 honors the sequential id strategy
`adrkeep audit` MUST NOT report `ADR002` for a numbered record with status `proposed` when `id_strategy = sequential`, since `propose` assigns the number there; `--pre-merge` SHALL still report `ADR006` for it.

#### Scenario: Sequential proposal passes audit but not the merge gate
- **WHEN** `id_strategy = sequential` and `adrkeep propose "Seq one"` creates `0001-seq-one.md`
- **THEN** `adrkeep audit` exits `0` and `adrkeep audit --pre-merge` exits `1` with `ADR006`

### Requirement: Audit refuses a missing records directory
`adrkeep audit` MUST fail with `CONFIG_ERROR` (exit `2`) naming the path when the effective `records_dir` is not a directory. `--compat-pyadr` SHALL keep pyadr 0.19.0's pass with zero records. An existing empty directory MUST still pass.

#### Scenario: Missing records directory fails the gate
- **WHEN** `.adr.toml` sets `records_dir = "docs/adr"`, the folder does not exist, and `adrkeep audit --pre-merge --format json` runs
- **THEN** it exits `2` with diagnostic `CONFIG_ERROR`, while `adrkeep audit --compat-pyadr` exits `0`

### Requirement: Template decision consistency (ADR014)
`adrkeep audit` MUST report `ADR014` as an error when `default_archetype` differs from the `template` of the single accepted, non-superseded ADR with `decides: template`, when two such ADRs are live, or when the named template is not a known archetype. A repository with no template ADR MUST produce no `ADR014` finding, so upgrades never fail `--deny-warnings`; `adrkeep audit --json` instead reports `template_decision: null` in the audit data.

#### Scenario: Config edited without a decision
- **WHEN** `.adr.toml` is changed to `default_archetype = "madr-3"` while the live template ADR names `default`
- **THEN** `adrkeep audit --format json` reports `ADR014` and exits `1`

#### Scenario: Legacy repository without a template ADR stays green
- **WHEN** `adrkeep audit --deny-warnings` runs on a pyadr-migrated repository with no `decides: template` record
- **THEN** it exits `0`, reports no `ADR014`, and `--json` shows `template_decision: null`

#### Scenario: First template ADR turns enforcement on
- **WHEN** the same repository accepts its first `template-decision` ADR and `.adr.toml` is then hand-edited to another template
- **THEN** `adrkeep audit` reports `ADR014` and exits `1`

### Requirement: Empty required sections (ADR015)
`adrkeep audit` MUST report `ADR015` as an error for an accepted record whose required section holds no text outside comments and code fences, honoring `enforce_strict_after_id` grandfathering. It applies to Format v2 records only, so upgraded pyadr logs stay green, and an accepted record that still carries the prose `propose` writes by default fails `ADR005`.

#### Scenario: Empty Decision section fails
- **WHEN** accepted `0007` has a `## Decision` heading followed directly by `## Consequences`
- **THEN** `adrkeep audit` reports `ADR015` for `0007` and exits `1`

### Requirement: Records follow the template in force
`adrkeep audit` SHALL validate each Format v2 record against the template named by the template ADR with the highest ID below the record's ID, counting superseded template ADRs as history, and MUST report `ADR004` when a general-purpose record uses another archetype. Records below every template ADR keep their own archetype. Special-purpose archetypes (waivers, contracts) keep their own schema.

#### Scenario: Record written before a template switch keeps its template
- **WHEN** `0003` uses `default` and template ADR `0005` switches to `madr-4`
- **THEN** `adrkeep audit --deny-warnings` exits `0` and `0006` written as `default` reports `ADR004`

#### Scenario: Draft accepted after a switch uses the new template
- **WHEN** a `default` draft is proposed before template ADR `0005` (`madr-4`) is accepted, then accepted as `0006`
- **THEN** `adrkeep audit` reports `ADR004` for `0006` with a hint to redraft under `madr-4`

#### Scenario: Record before the first template ADR
- **WHEN** `0002` predates the first template ADR `0010` and declares `archetype: security-waiver`
- **THEN** `adrkeep audit` validates `0002` against `security-waiver`, not the template named by `0010`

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

### Requirement: affects globs see dot-directories
`ADR010` and `ADR011` scanning MUST include dot-files and dot-directories (such as `.github/`) that are not ignored by `.gitignore`, skipping only `.git`.

#### Scenario: Workflow file under .github
- **WHEN** an accepted ADR has `affects: [".github/workflows/ci.yml"]` and the file exists
- **THEN** `adrkeep audit --deny-warnings` exits `0` with no `ADR010`

### Requirement: Superseded records name their successor
`ADR009` MUST report an error when a record has status `superseded` and no `superseded_by`, except under `--compat-pyadr`.

#### Scenario: Hand-edited superseded status
- **WHEN** `0001` has `status: superseded` and no `superseded_by`
- **THEN** `adrkeep audit --pre-merge` exits `1` with `ADR009`

#### Scenario: Lifecycle supersede stays clean
- **WHEN** `adrkeep supersede 0001 0002` links two accepted records
- **THEN** `adrkeep audit --pre-merge --deny-warnings` exits `0`

### Requirement: Index drift is audited
When `<records_dir>/index.md` exists, audit MUST report warning `ADR012` if it differs from what `adrkeep index` would write (keeping the file's Mermaid choice, ignoring line-ending and trailing-whitespace differences). An `index.md` that exists but cannot be read as UTF-8 MUST also be reported as `ADR012`. Audit MUST skip the check when `index.md` is absent, when any record failed to parse, and under `--compat-pyadr`.

#### Scenario: Record added without index
- **WHEN** an accepted ADR is written by hand after `adrkeep index`
- **THEN** `adrkeep audit --pre-merge --deny-warnings` exits `1` with `ADR012`, and exits `0` after `adrkeep index`

#### Scenario: No index file
- **WHEN** `records_dir` has no `index.md`
- **THEN** audit reports no `ADR012`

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

### Requirement: Audit can be limited to changed files

With `--base <rev> --changed-only`, audit SHALL leave out findings whose file has not changed since the merge-base of `<rev>` and `HEAD` (committed, staged, unstaged or untracked), and SHALL report how many it left out. `ADR001` and `ADR009` to `ADR014` findings MUST always stay, and nothing is left out when the branch changed the config or a template. `--changed-only` without `--base` or with `--fix` MUST exit `2`.

#### Scenario: Old findings do not block a new pull request
- **WHEN** a record on `main` has an empty Decision section, a branch adds a clean record, and `adrkeep audit --base main --changed-only --json` runs
- **THEN** it exits `0` with `data.unchanged_count` of `1`, and the same audit without `--changed-only` exits `1`

#### Scenario: A break in an unchanged record still fails
- **WHEN** the branch adds a record that reuses an ID of an unchanged record
- **THEN** the audit exits `1` with `ADR001`
