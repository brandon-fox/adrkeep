# Lifecycle Graph Specification

## Purpose

Manages ADR repository initialization, collision-free drafting, deterministic state transitions, atomic bidirectional supersession, filename synchronization, dry-run/in-place migration, and index generation while enforcing invariants `I1`–`I4`.

## Requirements

### Requirement: Lifecycle JSON contract

All mutating lifecycle commands (`init`, `propose`, `accept`, `reject`, `deprecate`, `supersede`, `index`, `sync`) SHALL support `--json` and emit `CliEnvelope<LifecycleReport>` matching `schemas/cli-envelope.schema.json` and `schemas/lifecycle-result.schema.json`.

#### Scenario: Initializing a Format v2 repository emits valid envelope
- **WHEN** `adrkeep init --format v2 --json` runs in an empty directory
- **THEN** `.adr.toml`, `docs/adr/0000-record-architecture-decisions.md`, and `docs/adr/index.md` are created and stdout validates against `lifecycle-result.schema.json`

### Requirement: Collision-free drafting and proposal metadata

`adrkeep propose` SHALL write `XXXX-<slug>.md` with `status: proposed` under `draft-xxxx` (`I1`) or next `NNNN-<slug>.md` under `sequential`, supporting `--type`, `--owner`, `--decider`, `--tag`, `--affects`, `--review-after`, `--from-json`, and git `--branch`/`--stage`/`--commit`.

#### Scenario: Parallel draft proposals do not collide on IDs
- **WHEN** two features run `adrkeep propose` under `draft-xxxx`
- **THEN** both create distinct `XXXX-<slug>.md` files with `status: proposed` and `numeric_id = null`

### Requirement: Proposed draft promotion and rejection

`adrkeep accept` and `adrkeep reject` SHALL promote a `proposed` ADR to `accepted` or `rejected` with the next 4-digit `NNNN-<slug>.md`, removing the prior `XXXX-*` file, auto-resolving a sole proposed draft when target is omitted, or failing with `NO_PROPOSED_ADR`/`AMBIGUOUS_PROPOSED_ADR`. A target of `XXXX` (any case) SHALL name the sole `XXXX-*` draft under the same rules.

#### Scenario: Omitted target fails deterministically when multiple drafts exist
- **WHEN** `adrkeep accept --json` runs with two `XXXX-*.md` drafts present
- **THEN** the command exits `2` with diagnostic code `AMBIGUOUS_PROPOSED_ADR` and mutates no files

#### Scenario: XXXX names the lone draft
- **WHEN** `pyadr accept XXXX` runs with exactly one `XXXX-use-d.md` draft
- **THEN** it exits `0`, writes `0001-use-d.md` and removes `XXXX-use-d.md`

### Requirement: Monotonic terminal state protection

Once an ADR reaches `rejected`, `deprecated`, or `superseded` (`I3`), lifecycle transitions out of that terminal state MUST fail with `INVALID_STATE_TRANSITION` (exit code `1`); `adrkeep deprecate` SHALL permit transitions only from `accepted`.

#### Scenario: Deprecating a rejected ADR fails without disk changes
- **WHEN** `adrkeep deprecate 0001 --json` targets a `rejected` record
- **THEN** the command exits `1` with code `INVALID_STATE_TRANSITION` and leaves the record unchanged

### Requirement: Atomic bidirectional supersession DAG

`adrkeep supersede <old> <new> [--accept]` MUST reject self-loops, non-accepted targets (unless `--accept` promotes a proposed replacement), and cycles (`I2`) with `ADR009` before disk writes, and atomically update `<old>` (`superseded`, `superseded_by`) and `<new>` (`supersedes`).

#### Scenario: Cyclic supersession aborts with zero file mutations
- **WHEN** `0001` already supersedes `0002` and `adrkeep supersede 0002 0001` or `0001 0002` runs
- **THEN** the command exits non-zero with `ADR009` and leaves both files untouched

### Requirement: Filename sync never overwrites another file

`adrkeep sync` and `helper sync-filename` MUST fail with `ADR_ALREADY_EXISTS`, writing nothing, when a destination is occupied by a file that is not itself renamed in the same run.

#### Scenario: Targeted sync does not overwrite another ADR
- **WHEN** `XXXX-a.md` is titled `B`, `XXXX-b.md` is titled `A`, and `pyadr helper sync-filename docs/adr/XXXX-a.md` runs
- **THEN** it exits non-zero and both files keep their content

### Requirement: Index generation and filename sync

`adrkeep index [--mermaid]` (`pyadr toc`) SHALL group records by status with optional Mermaid lineage, and `adrkeep sync` SHALL align filenames with `# Title` slugs. Format v1 to v2 conversion (`migrate`) was removed under ADR-0008; it is kept at the `pre-deferred-removal` tag.

#### Scenario: Sync renames a file whose slug drifted from its title
- **WHEN** `docs/adr/0001-old-name.md` has the title `# Use PostgreSQL Storage` and `adrkeep sync --json` runs
- **THEN** the file is renamed to `0001-use-postgresql-storage.md` and the command exits `0`
