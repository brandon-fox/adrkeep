## MODIFIED Requirements

### Requirement: Lifecycle JSON contract

All mutating lifecycle commands (`init`, `propose`, `accept`, `reject`, `deprecate`, `supersede`, `index`, `sync`) SHALL support `--json` and emit `CliEnvelope<LifecycleReport>` matching `schemas/cli-envelope.schema.json` and `schemas/lifecycle-result.schema.json`.

#### Scenario: Initializing a Format v2 repository emits valid envelope
- **WHEN** `adrkeep init --format v2 --json` runs in an empty directory
- **THEN** `.adr.toml`, `docs/adr/0000-record-architecture-decisions.md`, and `docs/adr/index.md` are created and stdout validates against `lifecycle-result.schema.json`

## REMOVED Requirements

### Requirement: Index generation, filename sync, and dry-run v1 migration

**Reason**: `migrate` was deferred by ADR-0008 and removed (#71); restore from the `pre-deferred-removal` tag.

**Migration**: `index` and `sync` move unchanged to "Index generation and filename sync".

## ADDED Requirements

### Requirement: Index generation and filename sync

`adrkeep index [--mermaid]` (`pyadr toc`) SHALL group records by status with optional Mermaid lineage, and `adrkeep sync` SHALL align filenames with `# Title` slugs. Format v1 to v2 conversion (`migrate`) was removed under ADR-0008; it is kept at the `pre-deferred-removal` tag.

#### Scenario: Sync renames a file whose slug drifted from its title
- **WHEN** `docs/adr/0001-old-name.md` has the title `# Use PostgreSQL Storage` and `adrkeep sync --json` runs
- **THEN** the file is renamed to `0001-use-postgresql-storage.md` and the command exits `0`
