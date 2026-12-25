Feature: MADR 2 supersession matches pyadr
  In order to drop adrkeep in for pyadr
  As a pyadr user
  I want one-sided superseded by links to pass ADR009

  Background:
    Given an initialized v2 repository

  @issue-78 @req:templates-and-audit/madr-2-one-sided-supersession
  Scenario: A one-sided MADR 2 "superseded by" passes like pyadr
    Given file "docs/adr/0002-old-way.md" containing:
      """
      # Old way

      * Status: superseded by [ADR-0003](0003-new-way.md)
      * Date: 2020-01-01

      ## Context and Problem Statement

      C.

      ## Decision Outcome

      D.
      """
    And file "docs/adr/0003-new-way.md" containing:
      """
      # New way

      * Status: accepted
      * Date: 2020-02-01

      ## Context and Problem Statement

      C.

      ## Decision Outcome

      D.
      """
    When I invoke the "adrkeep" entrypoint with args "audit --format json"
    Then the command exits with code 0
    When I invoke the binary as "pyadr" with args "check-adr-repo"
    Then the command exits with code 0
