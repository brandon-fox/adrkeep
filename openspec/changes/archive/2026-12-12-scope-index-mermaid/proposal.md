## Why

`index --mermaid` drew only `supersedes`, showed no status, and outgrows Mermaid's limits between 100 and 1,000 decisions (measured 2026-12-12: 719 edges / 153 KB at 1,000). Part of #99.

## What Changes

- The index graph reuses `adrkeep graph`'s Mermaid: status styles, dashed `relates_to`.
- Scoped to stay within 500 edges and 50,000 characters, (drop unlinked decisions, then ID-only labels, then links from active decisions), with a note naming `adrkeep graph --json`; omitted with a marker when nothing fits, so a refresh keeps the opt-in.

## Impact

- Specs: `lifecycle-graph`. No schema change.
- BDD: `tests/features/lineage_graph.feature`.

Measured on generated v2 repos (debug build): 100 decisions draw in full (9.5 KB, 47 edges); 1,000 draw linked decisions by ID (40.8 KB, 475 edges); 9,999 omit the graph (4,760 edges).
