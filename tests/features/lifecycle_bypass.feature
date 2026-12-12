Feature: Audit catches ADR lifecycle bypasses
  In order to trust that ADRs went through the lifecycle commands
  As a reviewer
  I want audit to flag records edited around propose, supersede and index

  @issue-119
  Scenario: A superseded record must name its successor
    Given an initialized v2 repository
    And file "docs/adr/0002-old-way.md" containing:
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
    Given an initialized v2 repository
    And an accepted ADR "0002" titled "Use synchronous payment retries"
    And an accepted ADR "0003" titled "Use idempotency keys with async backoff"
    When I run "adrkeep supersede 0002 0003 --json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 0

  @issue-119
  Scenario: An ADR added without re-running index is index drift
    Given an initialized v2 repository
    And an accepted ADR "0002" titled "Use synchronous payment retries"
    When I run "adrkeep index --json"
    Then the command exits with code 0
    Given an accepted ADR "0003" titled "Use idempotency keys with async backoff"
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR012"
    When I run "adrkeep index --json"
    And I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 0

  @issue-119
  Scenario: A repository without index.md has no index drift
    Given an isolated repository directory
    And an accepted ADR "0002" titled "Use synchronous payment retries"
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 0

  @issue-119
  Scenario: An unreadable index.md is reported, not skipped
    Given an initialized v2 repository
    And file "docs/adr/index.md" holds invalid UTF-8
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR012"
