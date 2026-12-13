Feature: Decision lineage graph
  In order to trace how decisions replaced and relate to each other
  As a developer or agent
  I want the lineage as data and as Mermaid text that existing renderers draw

  Background:
    Given an initialized v2 repository
    And file "docs/adr/0002-old-pool.md" containing:
      """
      ---
      status: superseded
      date: 2026-01-01
      superseded_by: "0003"
      ---

      # Old pool
      """
    And file "docs/adr/0003-new-pool.md" containing:
      """
      ---
      status: accepted
      date: 2026-02-01
      supersedes:
      - "0002"
      relates_to:
      - "0004"
      ---

      # New pool
      """
    And file "docs/adr/0004-metrics.md" containing:
      """
      ---
      status: accepted
      date: 2026-02-01
      ---

      # Metrics
      """

  @issue-99 @req:lifecycle-graph/decision-lineage-graph
  Scenario: Graph is available as data
    When I invoke the "adrkeep" entrypoint with args "graph --json"
    Then the command exits with code 0
    And JSON path "data.nodes" has length 5
    And JSON path "data.nodes.3.status" equals string "accepted"
    And JSON path "data.nodes.3.path" equals string "docs/adr/0003-new-pool.md"
    And JSON path "data.edges.0.from" equals string "0003"
    And JSON path "data.edges.0.to" equals string "0002"
    And JSON path "data.edges.0.relation" equals string "supersedes"
    And JSON path "data.edges.1.to" equals string "0004"
    And JSON path "data.edges.1.relation" equals string "relates_to"

  @issue-99 @req:lifecycle-graph/decision-lineage-as-mermaid
  Scenario: Graph prints Mermaid with status styles and both relations
    When I invoke the "adrkeep" entrypoint with args "graph"
    Then the command exits with code 0
    And stdout contains "ADR_0003 -->|supersedes| ADR_0002"
    And stdout contains "ADR_0003 -.->|relates to| ADR_0004"
    And stdout contains ":::superseded"
    And stdout contains "classDef accepted"

  @issue-99 @req:lifecycle-graph/decision-lineage-as-mermaid
  Scenario: Graph focuses on one decision's neighbourhood
    Given file "docs/adr/0005-unrelated.md" containing:
      """
      ---
      status: accepted
      date: 2026-03-01
      ---

      # Unrelated
      """
    When I invoke the "adrkeep" entrypoint with args "graph ADR-2 --json"
    Then the command exits with code 0
    And JSON path "data.nodes" has length 3
    And JSON path "data.edges" has length 2

  @issue-99 @issue-106 @req:lifecycle-graph/decision-lineage-graph
  Scenario: Graph refuses duplicate IDs
    Given file "docs/adr/0004-clash.md" containing:
      """
      ---
      status: accepted
      date: 2026-03-01
      ---

      # Clash
      """
    When I invoke the "adrkeep" entrypoint with args "graph --json"
    Then the command exits with code 1
    And the JSON diagnostics contain code "ADR001"

  @issue-99 @req:lifecycle-graph/index-lineage-graph-stays-renderable
  Scenario: Index graph shows status and every relation
    When I invoke the "adrkeep" entrypoint with args "index --mermaid"
    Then the command exits with code 0
    And the file "docs/adr/index.md" contains "ADR_0003 -->|supersedes| ADR_0002"
    And the file "docs/adr/index.md" contains "ADR_0003 -.->|relates to| ADR_0004"
    And the file "docs/adr/index.md" contains "0002: Old pool"
    And the file "docs/adr/index.md" contains "]:::superseded"
    And the file "docs/adr/index.md" contains "[0003 - New pool](0003-new-pool.md)"

  @issue-99 @req:agent-context-mcp/context-reports-decision-lineage
  Scenario: Context shows what an active decision replaced
    When I invoke the "adrkeep" entrypoint with args "context --json"
    Then the command exits with code 0
    And JSON path "data.active_decisions.2.id" equals string "0003"
    And the JSON array "data.active_decisions.2.supersedes" contains "0002"
