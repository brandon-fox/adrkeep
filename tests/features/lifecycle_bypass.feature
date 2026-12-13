Feature: Audit catches ADR lifecycle bypasses
  In order to trust that ADRs went through the lifecycle commands
  As a reviewer
  I want audit to flag records edited around propose, supersede and index

  Background:
    Given an initialized v2 repository

  @issue-119
  Scenario: A superseded record must name its successor
    Given file "docs/adr/0002-old-way.md" containing:
      """
      ---
      status: superseded
      date: 2026-01-01
      ---
      # Old way

      ## Context and Problem Statement

      C.

      ## Decision Outcome

      D.

      ## Consequences

      E.
      """
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR009"

  @issue-119
  Scenario: A legit supersede stays clean
    Given an accepted ADR "0002" titled "Use synchronous payment retries"
    And an accepted ADR "0003" titled "Use idempotency keys with async backoff"
    When I run "adrkeep supersede 0002 0003 --json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 0
