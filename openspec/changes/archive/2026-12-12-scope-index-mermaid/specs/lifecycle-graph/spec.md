## ADDED Requirements

### Requirement: Index lineage graph stays renderable
> **Tier:** experimental (ADR on lineage as data).

`adrkeep index --mermaid` SHALL embed the same Mermaid as `adrkeep graph`, keeping file links in the list below it. The graph MUST stay within 500 edges and 50,000 characters: it SHALL drop decisions without links, then label nodes by ID only, then keep only links from accepted or proposed decisions, then omit the graph, each time saying so and naming `adrkeep graph --json`. A later refresh MUST keep the `--mermaid` opt-in.

#### Scenario: Index graph shows status and every relation
- **WHEN** `0002` supersedes `0001` and relates to `0003`, and `adrkeep index --mermaid` runs
- **THEN** `index.md` draws `0002 -->|supersedes| 0001` solid, `0002 -.->|relates to| 0003` dashed, styles each node by status and links each record in the list

#### Scenario: Graph stays renderable in large repositories
- **WHEN** the whole graph exceeds 500 edges or 50,000 characters
- **THEN** `index.md` holds a scoped graph or an omission note naming `adrkeep graph --json`, while `adrkeep graph --json` still returns every node and edge
