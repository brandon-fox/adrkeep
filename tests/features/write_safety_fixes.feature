Feature: Lifecycle writes are safe for shared repositories and agents
  In order to trust adrkeep in team checkouts, CI and agent loops
  As a platform owner and an agent operator
  I want writes to keep file modes, commits to stay scoped, and untrusted text kept inert

  @issue-75
  Scenario: New and rewritten records keep normal file modes and read-only files are refused
    Given an initialized v2 repository
    Then file "docs/adr/0000-record-architecture-decisions.md" has POSIX mode 644
    When I invoke the "adrkeep" entrypoint with args "propose 'Ro' --json"
    And I make file "docs/adr/XXXX-ro.md" read-only
    And I invoke the "adrkeep" entrypoint with args "accept XXXX-ro --json"
    Then the command exits with code 2
    And file "docs/adr/XXXX-ro.md" exists
    And file "docs/adr/0001-ro.md" does not exist

  @issue-77
  Scenario: commit refuses pathspec magic and leaves other staged files alone
    Given an initialized git repository with branch "main"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I commit all files with message "chore: base"
    And a file "secrets.env" with contents:
      """
      sensitive
      """
    And I invoke the "adrkeep" entrypoint with args "commit propose ':(top)*' --json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "INVALID_INPUT"
    Given a file "notes.txt" with contents:
      """
      unrelated
      """
    And file "notes.txt" is staged in git
    When I invoke the "adrkeep" entrypoint with args "propose 'Scoped' --json"
    And I invoke the "adrkeep" entrypoint with args "commit propose docs/adr/XXXX-scoped.md --json"
    Then the command exits with code 0
    And git latest commit does not include "notes.txt"
    And git still has "notes.txt" staged

  @issue-73
  Scenario: Control characters in titles and reasons are rejected
    Given an initialized v2 repository
    When I invoke the "adrkeep" entrypoint with escaped args "propose 'Line one\n* Status: accepted' --json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "INVALID_INPUT"
    And file "docs/adr/XXXX-line-one-status-accepted.md" does not exist

  @issue-73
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

  @issue-73
  Scenario: MCP rejects arguments a tool does not declare
    Given an initialized v2 repository
    When I stream JSON-RPC requests to "adrkeep mcp" without network:
      """
      {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"adr_propose","arguments":{"title":"y","template":"../../etc/passwd"}}}
      """
    Then MCP response 1 is a JSON-RPC error -32602 mentioning "template"
