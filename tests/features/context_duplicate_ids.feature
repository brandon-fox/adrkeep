Feature: Context fails closed on duplicate ADR IDs
  In order to never hand an agent a partial set of decisions
  As an agent consuming adrkeep context
  I want context to refuse to answer while two records share an ID

  Background:
    Given an initialized v2 repository
    And file "docs/adr/0001-alpha.md" containing:
      """
      ---
      status: accepted
      date: 2026-01-01
      ---

      # Alpha
      """
    And file "docs/adr/0001-gamma.md" containing:
      """
      ---
      status: superseded
      date: 2026-01-01
      superseded_by: "0002"
      ---

      # Gamma
      """
    And file "docs/adr/0002-beta.md" containing:
      """
      ---
      status: accepted
      date: 2026-01-01
      ---

      # Beta
      """

  @issue-106 @req:agent-context-mcp/context-fails-closed-on-duplicate-ids
  Scenario: The CLI refuses an ambiguous record set
    When I invoke the "adrkeep" entrypoint with args "context --json"
    Then the command exits with code 1
    And the JSON diagnostics contain code "ADR001"
    And stdout contains "0001-alpha.md"
    And stdout contains "0001-gamma.md"
    And JSON field "ok" is false

  @issue-106 @req:agent-context-mcp/context-fails-closed-on-duplicate-ids
  Scenario: The MCP tool refuses an ambiguous record set
    When I stream JSON-RPC requests to "adrkeep mcp" without network:
      """
      {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"adr_context_for_paths","arguments":{"paths":["src/x.rs"]}}}
      """
    Then MCP response 1 contains text "0001-gamma.md"
