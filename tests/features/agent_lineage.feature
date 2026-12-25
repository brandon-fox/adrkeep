Feature: How decisions came about, for agents
  In order to explain and respect the decisions behind the code
  As a coding agent
  I want their lineage, their past state, and a reminder when I edit a governed file

  @issue-204 @req:agent-context-mcp/built-in-offline-stdio-mcp-server
  Scenario: Lineage of one decision over MCP
    Given an initialized v2 repository
    And an accepted ADR "0002" titled "Use Memcached"
    And an accepted ADR "0003" titled "Use Redis"
    And an accepted ADR "0004" titled "Use Rust"
    When I run "adrkeep supersede 0002 0003"
    And I stream JSON-RPC requests to "adrkeep mcp" without network:
      """
      {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"adr_graph","arguments":{"id":"3"}}}
      {"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"adr_graph","arguments":{"id":"0099"}}}
      """
    Then the lineage in MCP response 1 is "0003 supersedes 0002" between "0002 0003"
    And MCP response 2 contains text "No ADR with ID '0099'"

  @issue-202 @req:agent-context-mcp/context-as-of-a-past-date-or-ref
  Scenario Outline: Decisions in force "<when>"
    Given an initialized v2 repository
    And an accepted ADR "0002" affecting "src/**"
    And everything is committed on 2026-01-15
    And an accepted ADR "0003" affecting "src/**"
    When I run "adrkeep supersede 0002 0003"
    And everything is committed on 2026-06-01
    And I run "adrkeep context src/cache.py --as-of <when> --json"
    Then the command exits with code 0
    And JSON "data.active_decisions" contains only ID "<active>"

    Examples:
      | when       | active |
      | 2026-01-15 | 0002   |
      | 2026-05-31 | 0002   |
      | main       | 0003   |
      | 2026-06-01 | 0003   |

  @issue-202 @req:agent-context-mcp/context-as-of-a-past-date-or-ref
  Scenario Outline: "<arguments>" gives an error, not an empty answer
    Given an initialized v2 repository
    And everything is committed on 2026-01-15
    When I run "adrkeep context <arguments>"
    Then the command exits with code <code>
    And stderr contains "<reason>"

    Examples:
      | arguments                        | code | reason                      |
      | --as-of 2025-12-31               | 2    | history starts after        |
      | --as-of no-such-tag              | 2    | no-such-tag                 |
      | --as-of=--all                    | 2    | --all                       |
      | --as-of 2026-01-15 --diff HEAD   | 2    | cannot be used with         |

  @issue-203 @req:agent-context-mcp/pre-edit-hook-names-the-governing-decisions
  Scenario: An agent that edits a governed file is told the decision
    Given an initialized v2 repository
    And an accepted ADR "0042" affecting "src/payments/**"
    When a coding agent is about to edit "src/payments/new/retry.py"
    Then the edit goes ahead and the agent is told about "0042"

  @issue-203 @req:agent-context-mcp/pre-edit-hook-names-the-governing-decisions
  Scenario Outline: The hook stays silent for "<file>"
    Given an initialized v2 repository
    And an accepted ADR "0042" affecting "src/payments/**"
    When a coding agent is about to edit "<file>"
    Then the command exits with code 0
    And stdout is empty

    Examples:
      | file               |
      | docs/readme.txt    |
      | ../elsewhere/a.py  |

  @issue-203 @req:agent-context-mcp/pre-edit-hook-names-the-governing-decisions
  Scenario: An event the hook cannot read does not block the edit
    Given an initialized v2 repository
    When the hook receives "not json"
    Then the command exits with code 0
    And stdout is empty
