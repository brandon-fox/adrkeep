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

### Requirement: Template changes are decisions
`adrkeep propose --type template-decision --template <name>` SHALL draft an ADR with `decides: template`, and `adrkeep accept` on it MUST supersede the previous live template ADR and set `default_archetype` in `.adr.toml`. Each file write is atomic and ordered new ADR, old ADR, config last; multi-file atomicity is NOT claimed. Re-running `accept` completes an interrupted switch idempotently.

#### Scenario: Switching template via a new ADR
- **WHEN** a `template-decision` ADR naming `madr-4-minimal` is accepted in a repository whose live template ADR is `0001`
- **THEN** `0001` has `status: superseded` with `superseded_by` the new record and `.adr.toml` has `default_archetype = "madr-4-minimal"`

#### Scenario: Interrupted accept is resumable
- **WHEN** `accept` of a template-decision ADR stops after writing the new ADR but before `.adr.toml`
- **THEN** re-running `adrkeep accept` completes the switch with exit `0`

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

### Requirement: Index lineage graph stays renderable
> **Tier:** experimental (ADR on lineage as data).

`adrkeep index --mermaid` SHALL embed the same Mermaid as `adrkeep graph`, keeping file links in the list below it. The graph MUST stay within 500 edges and 50,000 characters: it SHALL drop decisions without links, then label nodes by ID only, then keep only links from accepted or proposed decisions, then omit the graph, each time saying so and naming `adrkeep graph --json`. A later refresh MUST keep the `--mermaid` opt-in.

#### Scenario: Index graph shows status and every relation
- **WHEN** `0002` supersedes `0001` and relates to `0003`, and `adrkeep index --mermaid` runs
- **THEN** `index.md` draws `0002 -->|supersedes| 0001` solid, `0002 -.->|relates to| 0003` dashed, styles each node by status and links each record in the list

#### Scenario: Graph stays renderable in large repositories
- **WHEN** the whole graph exceeds 500 edges or 50,000 characters
- **THEN** `index.md` holds a scoped graph or an omission note naming `adrkeep graph --json`, while `adrkeep graph --json` still returns every node and edge

### Requirement: Decision impact
> **Tier:** experimental (ADR on lineage as data).

`adrkeep inspect <target> --impact [--json]` SHALL list each `affects:` glob with its matched file count and up to 50 files, and each citing source comment with its line, by the rules of audit `ADR010` / `ADR011`, matching `schemas/impact.schema.json`. A superseded decision SHALL name its first non-superseded successor in `governed_by`. Duplicate IDs MUST fail with `ADR001`.

#### Scenario: A decision shows its impact
- **WHEN** ADR `0002` affects `src/db/**`, two files match, `src/db/pool.rs` cites `ADR-0002` on line 1, and `adrkeep inspect 0002 --impact --json` runs
- **THEN** `data.globs` holds `src/db/**` with `matched_files` `2` and `data.citations` holds `src/db/pool.rs` line `1`

#### Scenario: Superseded decisions point forward
- **WHEN** `0001` is superseded by accepted `0002` and `adrkeep inspect 0001 --impact --json` runs
- **THEN** `data.governed_by.id` is `0002`

### Requirement: Impact never hides what it did not scan
`inspect --impact` SHALL scan citations whatever `scan_code_refs` says (that toggle governs audit only), and SHALL list in `unreadable` every path the walk could not read rather than report a silently partial result.

#### Scenario: Audit toggle does not hide citations
- **WHEN** `scan_code_refs = false` and a source comment cites `ADR-0002`
- **THEN** `adrkeep inspect 0002 --impact --json` still lists that citation

### Requirement: Typed links between decisions
> **Tier:** experimental.

`adrkeep link FROM amends|relates-to TO` SHALL add TO's number to that frontmatter list of FROM and change no other record. It MUST exit `2`, writing nothing, when both name one record, TO has no number, or FROM is a MADR 2.1.2 record, and `1` when `amends` names a decision that is not accepted. The graph and Mermaid SHALL show `amends` edges. `ADR009` MUST report a link to a missing record: an error for `amends`, a warning for `relates_to`.

#### Scenario: Amend a decision
- **WHEN** `adrkeep link 0003 amends 0002` runs on two accepted records
- **THEN** `0003` lists `amends: ['0002']`, `0002` is unchanged, and `adrkeep graph --json` holds `0003 amends 0002`
