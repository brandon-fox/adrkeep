Feature: affects globs may point into dot-directories
  In order to record decisions about CI, editor and hook configuration
  As an architect
  I want ADR010 to see tracked files under directories such as .github

  @issue-95 @req:templates-and-audit/affects-globs-see-dot-directories
  Scenario: An affects glob under .github is live
    Given an initialized v2 repository
    And file "docs/adr/0002-pin-ci-actions.md" containing:
      """
      ---
      status: accepted
      date: 2020-01-01
      affects:
        - ".github/workflows/ci.yml"
      ---

      # Pin CI actions

      ## Context

      C.

      ## Decision

      D.

      ## Consequences

      Q.
      """
    And a file ".github/workflows/ci.yml" with contents:
      """
      name: ci
      """
    When I run "adrkeep index --json"
    And I invoke the "adrkeep" entrypoint with args "audit --deny-warnings --format json"
    Then the command exits with code 0
