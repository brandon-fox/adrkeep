Feature: Typed links between decisions
  In order to see which decisions belong together
  As a maintainer or a coding agent
  I want amendments and relations recorded as data, not only in prose

  Background:
    Given an initialized v2 repository
    And an accepted ADR "0002" titled "Use Redis"
    And an accepted ADR "0003" titled "Cap Redis memory"

  @issue-121 @req:lifecycle-graph/typed-links-between-decisions
  Scenario: An amendment is written once and shown from both sides
    Given an empty git repository
    When I commit all files on branch "main"
    And I create and checkout git branch "feature"
    And I run "adrkeep link 0003 amends 0002 --json"
    Then the command exits with code 0
    And JSON path "data.primary_record.frontmatter.amends" has length 1
    And JSON path "data.action" equals string "link"
    When I run "adrkeep graph"
    Then stdout contains "ADR_0003 -->|amends| ADR_0002"
    When I run "adrkeep audit --base main"
    Then the command exits with code 0

  @issue-121 @req:agent-context-mcp/context-names-amendments
  Scenario: Agent context points from the older decision to its amendment
    When I run "adrkeep link 0003 amends 0002"
    And I run "adrkeep context"
    Then stdout contains "Amended by 0003"

  @issue-121 @req:agent-context-mcp/context-names-amendments
  Scenario: A retired amendment is not named
    When I run "adrkeep link 0003 amends 0002"
    And I run "adrkeep deprecate 0003 --reason 'No longer needed'"
    And I run "adrkeep context"
    Then stdout does not contain "Amended by"

  @issue-197 @req:lifecycle-graph/typed-links-between-decisions
  Scenario: Related decisions
    When I run "adrkeep link 0002 relates-to 0003"
    Then the command exits with code 0
    When I run "adrkeep graph"
    Then stdout contains "ADR_0002 -.->|relates to| ADR_0003"

  @issue-197 @req:lifecycle-graph/typed-links-between-decisions
  Scenario: Adding a link that is already there changes nothing
    Given file "docs/adr/0004-by-hand.md" containing:
      """
      ---
      status: accepted
      date: 2026-02-01
      relates_to: ['0002'] # written by hand
      ---

      # By hand
      """
    When I run "adrkeep link 0004 relates-to 0002"
    Then the command exits with code 0
    And the file "docs/adr/0004-by-hand.md" contains "['0002'] # written by hand"

  @issue-197 @req:lifecycle-graph/typed-links-between-decisions
  Scenario Outline: "<command>" is refused
    Given file "docs/adr/0004-old-format.md" containing:
      """
      # Old format

      * Status: rejected
      * Date: 2026-01-01
      """
    When I run "adrkeep propose draft --non-interactive"
    And I run "adrkeep <command>"
    Then the command exits with code <code>
    And the file "docs/adr/XXXX-draft.md" does not contain "amends"
    And stderr contains "<reason>"

    Examples:
      | command                   | code | reason                 |
      | link 0002 amends 0002     | 2    | cannot be linked to itself |
      | link 0004 relates-to 0002 | 2    | no field for links     |
      | link 0002 amends 0004     | 1    | rejected               |
      | link 0002 amends draft    | 2    | has no number yet      |

  @issue-121 @req:lifecycle-graph/typed-links-between-decisions
  Scenario: A link to a missing record is a finding
    Given file "docs/adr/0004-orphan.md" containing:
      """
      ---
      status: accepted
      date: 2026-02-01
      amends: ['0042']
      relates_to: ['0043']
      ---

      # Orphan

      ## Context

      Text.

      ## Decision

      Text.

      ## Consequences

      Text.
      """
    When I run "adrkeep audit"
    Then the command exits with code 1
    And stdout contains "error [ADR009] docs/adr/0004-orphan.md:4: Broken amends reference to unknown ADR '0042'."
    And stdout contains "warning [ADR009] docs/adr/0004-orphan.md:5: Broken relates_to reference to unknown ADR '0043'."
