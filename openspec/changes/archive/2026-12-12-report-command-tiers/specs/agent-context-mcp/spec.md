## MODIFIED Requirements

### Requirement: Offline capability and schema discovery

`adrkeep capabilities --json` MUST emit `CapabilitiesReport` conforming to `schemas/capabilities.schema.json` (persona, config summary, commands with their ADR-0008 `tier`, and the `ADR001`–`ADR011` catalog), and `adrkeep schema <kind>` SHALL serve all 8 embedded Draft 2020-12 schemas (`urn:adrkeep:schema:v1:*`) offline.

#### Scenario: Capabilities and schema queries execute with zero network I/O
- **WHEN** `adrkeep capabilities --json` and `adrkeep schema audit --json` run offline
- **THEN** both exit `0` with `ADR001`–`ADR011` and the `AdrAuditReport` Draft 2020-12 schema

#### Scenario: Capabilities expose the tier of every command
- **WHEN** `adrkeep capabilities --json` runs
- **THEN** every entry in `data.commands` has a `tier`, `migrate` is `deferred` and `mcp` is `experimental`
