## ADDED Requirements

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
