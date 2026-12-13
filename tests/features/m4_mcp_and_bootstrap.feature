@m4
Feature: Scoped ADR context budgeting, MCP resources/prompts/search, and agent bootstrap
  As an AI agent or engineer working across repositories
  I want token-budgeted diff/path context, full offline MCP resources/prompts, and idempotent agent bootstrapping
  So that architectural constraints are surfaced safely without stale guidance or network calls

  Scenario: Scoped adrkeep context with --diff main respects token budget and Invariant I6
    Given an empty git repository
    And a file ".adr.toml" with contents:
      """
      base_branch = "main"
      """
    And an accepted ADR "0001" titled "Idempotent Payment Retries" affecting "src/payments/**"
    And a rejected ADR "0002" titled "Shared Global Mutex" affecting "src/payments/**"
    When I commit all files on branch "main"
    And I create and checkout git branch "feat/retry"
    And a file "src/payments/retry.py" with contents:
      """
      def retry_payment():
          return True
      """
    And I run "adrkeep context --diff main --token-budget 260 --json"
    Then the command succeeds with exit code 0
    And the JSON envelope command is "context" and ok is true
    And the JSON path "data.diff_base" equals "main"
    And the JSON array "data.queried_paths" contains "src/payments/retry.py"
    And the JSON path "data.token_budget" is integer 260
    And the JSON path "data.token_estimate" is at most 260
    And active_decisions contains "0001" and omits "0002"
    And do_not_follow contains "0002" with status "rejected"

  Scenario: adrkeep init --agents bootstraps SKILL.md, AGENTS.md, and .mcp.json idempotently
    Given an empty git repository
    And a file ".mcp.json" with contents:
      """
      {
        "mcpServers": {
          "existing-tool": {
            "command": "echo",
            "args": ["ok"]
          }
        }
      }
      """
    When I run "adrkeep init --agents --json"
    Then the command succeeds with exit code 0
    And the file ".agents/skills/adr/SKILL.md" exists
    And the file "AGENTS.md" contains "adrkeep context"
    And the JSON file ".mcp.json" has server "existing-tool" and server "adrkeep"
    When I run "adrkeep init --agents --json"
    Then the command succeeds with exit code 0
    And the file "AGENTS.md" contains managed adrkeep section exactly once
    And the JSON file ".mcp.json" has server "existing-tool" and server "adrkeep"

  Scenario: adrkeep mcp exposes live resources, prompts, and adr_search with zero network
    Given an empty git repository
    And an accepted ADR "0001" titled "Zero Dependency Python Wrapper" affecting "python/**"
    When I stream JSON-RPC requests to "adrkeep mcp" without network:
      """
      {"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}
      {"jsonrpc":"2.0","id":2,"method":"resources/list"}
      {"jsonrpc":"2.0","id":3,"method":"resources/templates/list"}
      {"jsonrpc":"2.0","id":4,"method":"resources/read","params":{"uri":"adr://index"}}
      {"jsonrpc":"2.0","id":5,"method":"resources/read","params":{"uri":"adr://record/0001"}}
      {"jsonrpc":"2.0","id":6,"method":"resources/read","params":{"uri":"adr://schema/default"}}
      {"jsonrpc":"2.0","id":7,"method":"prompts/list"}
      {"jsonrpc":"2.0","id":8,"method":"prompts/get","params":{"name":"check_architectural_compliance","arguments":{"paths":"python/wrapper.py"}}}
      {"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"adr_search","arguments":{"query":"Python Wrapper"}}}
      """
    Then the MCP stream produces 9 valid JSON-RPC responses
    And MCP response 1 advertises resources and prompts capabilities
    And MCP response 2 lists resource "adr://index"
    And MCP response 3 lists templates "adr://record/{id}" and "adr://schema/{archetype}"
    And MCP response 4 contains text "Zero Dependency Python Wrapper"
    And MCP response 5 contains text "Zero Dependency Python Wrapper"
    And MCP response 6 contains text "required_sections"
    And MCP response 7 lists prompt "check_architectural_compliance" and "draft_adr_for_diff"
    And MCP response 8 contains text "python/wrapper.py"
    And MCP response 9 contains text "Zero Dependency Python Wrapper"

  Scenario: adrkeep mcp tools run the ADR lifecycle without the CLI
    Given an empty git repository
    And an accepted ADR "0001" titled "Record Decisions" affecting "docs/**"
    When I stream JSON-RPC requests to "adrkeep mcp" without network:
      """
      {"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}
      {"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"adr_capabilities","arguments":{}}}
      {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"adr_list_templates","arguments":{}}}
      {"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"adr_propose","arguments":{"title":"Use Postgres","decision":"We use Postgres.","tags":["db"],"affects":["db/**"]}}}
      {"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"adr_accept","arguments":{"id_or_path":"docs/adr/XXXX-use-postgres.md"}}}
      {"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"adr_propose","arguments":{"title":"Use Mongo"}}}
      {"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"adr_reject","arguments":{"id_or_path":"docs/adr/XXXX-use-mongo.md"}}}
      {"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"adr_propose","arguments":{"title":"Use Postgres 17"}}}
      {"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"adr_supersede","arguments":{"old_id":"0002","new_id":"docs/adr/XXXX-use-postgres-17.md","accept":true}}}
      {"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"adr_deprecate","arguments":{"id_or_path":"0001","reason":"Replaced by the handbook"}}}
      {"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"adr_get","arguments":{"id_or_path":"0002"}}}
      {"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"adr_list","arguments":{"status":"superseded"}}}
      {"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"adr_audit","arguments":{}}}
      """
    Then the MCP stream produces 13 valid JSON-RPC responses
    And no MCP tool call reports an error
    And MCP response 2 contains text "ADR011"
    And MCP response 3 contains text "legacy-madr2"
    And MCP response 5 contains text "0002-use-postgres.md"
    And MCP response 7 contains text "0003-use-mongo.md"
    And MCP response 9 contains text "0004-use-postgres-17.md"
    And MCP response 10 contains text "deprecated"
    And MCP response 11 contains text "superseded"
    And MCP response 12 contains text "Use Postgres"
    And MCP response 13 contains text "checked_records"
