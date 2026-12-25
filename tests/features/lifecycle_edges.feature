Feature: Lifecycle commands on the repositories people really have
  In order to trust adrkeep with an existing decision log
  As a maintainer
  I want every supported lifecycle command to hold up on mixed, old and awkward records

  Background:
    Given an initialized v2 repository

  @issue-67 @req:lifecycle-graph/proposed-draft-promotion-and-rejection
  Scenario: Rejecting a draft numbers it and lists it as rejected
    When I run "adrkeep propose 'Use Mongo'"
    And I run "adrkeep reject"
    Then the command exits with code 0
    And ADR "0002" remains "rejected" on disk
    And file "docs/adr/XXXX-use-mongo.md" does not exist
    And "docs/adr/index.md" lists "0002-use-mongo.md" under "Rejected Records"

  @issue-67 @req:lifecycle-graph/monotonic-terminal-state-protection
  Scenario: A rejected decision cannot be deprecated, accepted or superseded
    When I run "adrkeep propose 'Use Mongo'"
    And I run "adrkeep reject"
    And I run "adrkeep propose 'Use Postgres'"
    And I run "adrkeep accept"
    And I run "adrkeep deprecate 0002 --json"
    Then the command exits with code 1
    And the JSON diagnostics contain code "INVALID_STATE_TRANSITION"
    When I run "adrkeep accept 0002 --json"
    Then the command exits with code 1
    And the JSON diagnostics contain code "INVALID_STATE_TRANSITION"
    When I run "adrkeep supersede 0002 0003 --json"
    Then the command exits with non-zero code
    And ADR "0002" remains "rejected" on disk

  @issue-67 @req:lifecycle-graph/collision-free-drafting-and-proposal-metadata
  Scenario: Proposing the same title twice keeps the first draft
    Given file "docs/adr/XXXX-use-mongo.md" containing:
      """
      # Use Mongo

      * Status: proposed
      * Date: 2026-01-01

      first draft
      """
    When I run "adrkeep propose 'Use Mongo' --json"
    Then the command exits with code 1
    And the JSON diagnostics contain code "ADR_ALREADY_EXISTS"
    And the file "docs/adr/XXXX-use-mongo.md" contains "first draft"

  @issue-67 @req:lifecycle-graph/atomic-bidirectional-supersession-dag
  Scenario: A chain of supersessions keeps every link and refuses to close a loop
    When I run "adrkeep propose 'Pool one'"
    And I run "adrkeep accept"
    And I run "adrkeep propose 'Pool two'"
    And I run "adrkeep supersede 0002 XXXX-pool-two --accept"
    And I run "adrkeep propose 'Pool three'"
    And I run "adrkeep supersede 0003 XXXX-pool-three --accept"
    Then the command exits with code 0
    And ADR "0002" has status "superseded" and frontmatter "superseded_by" equal to "0003"
    And ADR "0003" has status "superseded" and frontmatter "superseded_by" equal to "0004"
    And ADR "0003" has status "superseded" and frontmatter "supersedes" containing "0002"
    When I run "adrkeep supersede 0004 0002 --json"
    Then the command exits with non-zero code
    And ADR "0004" remains "accepted" on disk

  @issue-67 @req:lifecycle-graph/index-generation-filename-sync-and-dry-run-v1-migration
  Scenario: sync renames a record whose title changed
    Given file "docs/adr/0002-old-name.md" containing:
      """
      # New name

      * Status: accepted
      * Date: 2026-01-01
      """
    When I run "adrkeep sync"
    Then the command exits with code 0
    And file "docs/adr/0002-new-name.md" exists
    And file "docs/adr/0002-old-name.md" does not exist

  @issue-67 @req:lifecycle-graph/index-generation-filename-sync-and-dry-run-v1-migration
  Scenario: Old and new record formats share one index and one list
    Given file "docs/adr/0002-old-format.md" containing:
      """
      # Old format

      * Status: accepted
      * Date: 2021-01-01
      """
    When I run "adrkeep propose 'New format'"
    And I run "adrkeep accept"
    And I run "adrkeep supersede 0002 0003"
    Then the command exits with code 0
    And "docs/adr/index.md" lists "0003-new-format.md" under "Accepted Records"
    And "docs/adr/index.md" lists "0002-old-format.md" under "Superseded Records"
    When I run "adrkeep list --status superseded"
    Then stdout contains "Old format"

  @issue-67 @req:dual-parser/format-preserving-atomic-writes
  Scenario Outline: A CRLF record keeps its line endings through <command>
    Given file "docs/adr/0002-windows.md" containing escapes:
      """
      # Windows\r\n\r\n* Status: <status>\r\n* Date: 2021-01-01\r\n\r\n## Context\r\n\r\nWritten on Windows.\r\n
      """
    When I run "adrkeep <command> 0002"
    Then the command exits with code 0
    And ADR "0002" remains "<after>" on disk
    And every line of file "docs/adr/0002-windows.md" ends with CRLF

    Examples:
      | command   | status   | after      |
      | accept    | proposed | accepted   |
      | deprecate | accepted | deprecated |

  @issue-67 @req:templates-and-audit/core-structural-and-link-audit-rules
  Scenario: Two records with one ID fail the check and are never picked at random
    Given file "docs/adr/0002-first.md" containing:
      """
      # First

      * Status: accepted
      * Date: 2026-01-01
      """
    And file "docs/adr/0002-second.md" containing:
      """
      # Second

      * Status: accepted
      * Date: 2026-01-01
      """
    When I run "pyadr check-adr-repo"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR001"
    When I run "adrkeep inspect 0002 --json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "AMBIGUOUS_ADR_TARGET"
