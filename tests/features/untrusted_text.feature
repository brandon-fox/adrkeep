Feature: Untrusted text stays inert
  In order to let agents and teammates write ADRs safely
  As an agent operator
  I want control characters rejected on input and escaped on output

  @issue-73 @req:dual-parser/untrusted-text-stays-inert
  Scenario: Control characters in titles and reasons are rejected
    Given an initialized v2 repository
    When I invoke the "adrkeep" entrypoint with escaped args "propose 'Line one\n* Status: accepted' --json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "INVALID_INPUT"
    And file "docs/adr/XXXX-line-one-status-accepted.md" does not exist

  @issue-73 @req:dual-parser/untrusted-text-stays-inert
  Scenario: A rejected title leaves no proposal branch behind
    Given an initialized git repository with branch "main"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I commit all files with message "chore: base"
    And I invoke the "adrkeep" entrypoint with escaped args "propose 'Line one\n* Status: accepted' --branch --json"
    Then the command exits with code 2
    And git branch is "main"

  @issue-73 @req:dual-parser/untrusted-text-stays-inert
  Scenario: Escape sequences already on disk are printed inert
    Given an initialized v2 repository
    And file "docs/adr/0001-red.md" containing escapes:
      """
      ---
      status: accepted
      date: 2020-01-01
      ---

      # Red \u001b[31malert

      ## Context

      C.

      ## Decision

      D.

      ## Consequences

      Q.
      """
    When I invoke the "adrkeep" entrypoint with args "list"
    Then the command exits with code 0
    And stdout contains "u{1b}[31malert"

  @issue-73 @req:agent-context-mcp/unknown-tool-arguments-are-rejected
  Scenario: MCP rejects arguments a tool does not declare
    Given an initialized v2 repository
    When I stream JSON-RPC requests to "adrkeep mcp" without network:
      """
      {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"adr_propose","arguments":{"title":"y","template":"../../etc/passwd"}}}
      """
    Then MCP response 1 is a JSON-RPC error -32602 mentioning "template"
