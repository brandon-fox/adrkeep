# Lifecycle Graph Specification

## Purpose

Manages ADR repository initialization, collision-free drafting, deterministic state transitions, atomic bidirectional supersession, filename synchronization, dry-run/in-place migration, and index generation while enforcing invariants `I1`–`I4`.

## Requirements

### Requirement: Lifecycle JSON contract

All mutating lifecycle commands (`init`, `propose`, `accept`, `reject`, `deprecate`, `supersede`, `index`, `sync`, `migrate`) SHALL support `--json` and emit `CliEnvelope<LifecycleReport>` matching `schemas/cli-envelope.schema.json` and `schemas/lifecycle-result.schema.json`.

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

### Requirement: Index generation, filename sync, and dry-run v1 migration

> **v0.1 tier:** `index` and `sync` are supported. The `migrate` clause and the scenario below are deferred and non-normative for v0.1.

`adrkeep index [--mermaid]` (`pyadr toc`) SHALL group records by status with optional Mermaid lineage; `adrkeep sync` SHALL align filenames with `# Title` slugs; `adrkeep migrate [--all] [--to-v2] [--dry-run]` SHALL convert v1 records or preview plans without writing disk under `--dry-run`.

#### Scenario: Dry-run migration leaves legacy files untouched
- **WHEN** `adrkeep migrate --all --dry-run --json` executes against Format v1 records
- **THEN** planned migrations return in `LifecycleReport` while source files remain byte-identical on disk

### Requirement: Filename sync never overwrites another file

`adrkeep sync` and `helper sync-filename` MUST fail with `ADR_ALREADY_EXISTS`, writing nothing, when a destination is occupied by a file that is not itself renamed in the same run.

#### Scenario: Targeted sync does not overwrite another ADR
- **WHEN** `XXXX-a.md` is titled `B`, `XXXX-b.md` is titled `A`, and `pyadr helper sync-filename docs/adr/XXXX-a.md` runs
- **THEN** it exits non-zero and both files keep their content

### Requirement: Decision lineage graph
> **Tier:** experimental (ADR on lineage as data).

`adrkeep graph --json` SHALL emit every record as a node (`id`, `title`, `status`, `date`, `path`) and every declared `supersedes` / `superseded_by` / `relates_to` link as one deduplicated edge (`from`, `to`, `relation`), supersession pointing from successor to predecessor, matching `schemas/graph.schema.json`. It MUST fail with `ADR001` when two records share an ID.

#### Scenario: Graph is available as data
- **WHEN** `0002` supersedes `0001` and relates to `0003`, and `adrkeep graph --json` runs
- **THEN** `data.nodes` lists every record and `data.edges` holds `0002 supersedes 0001` and `0002 relates_to 0003`

### Requirement: Decision lineage as Mermaid
`adrkeep graph [ID]` without `--json` SHALL print a Mermaid flowchart that styles nodes by status, draws `supersedes` solid and `relates_to` dashed, and emits no `click` lines. With `ID`, `graph` SHALL limit output to that decision's supersession chain and the decisions linked to it.

#### Scenario: Graph prints Mermaid
- **WHEN** `adrkeep graph` runs on the same records
- **THEN** stdout holds `ADR_0002 -->|supersedes| ADR_0001`, `ADR_0002 -.->|relates to| ADR_0003` and a `classDef` per status present
