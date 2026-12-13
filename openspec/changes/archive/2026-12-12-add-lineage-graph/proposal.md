## Why

Lineage (`supersedes`, `relates_to`) is parsed but only `supersedes` is drawn, and other tools must re-parse every record to read it (#99). Per the proposed ADR on lineage as data, adrkeep emits the graph and existing renderers draw it.

## What Changes

- New experimental `adrkeep graph [ID] [--json]`: nodes and edges as data, or Mermaid text; `ID` limits to one decision's neighbourhood.
- New `schemas/graph.schema.json` (`adrkeep schema graph`), the agent contract for #117.
- Unused `amends` relation removed from the model and `adr-record.schema.json`.

## Impact

- Specs: `lifecycle-graph`. Schemas: new `graph`, `adr-record` drops `amends` (never emitted).
- BDD: `tests/features/lineage_graph.feature`.
