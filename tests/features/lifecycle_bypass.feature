Feature: Audit catches ADR lifecycle bypasses
  In order to trust that ADRs went through the lifecycle commands
  As a reviewer
  I want audit to flag records edited around propose, supersede and index

  @issue-119 @req:templates-and-audit/superseded-records-name-their-successor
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

  @issue-119 @req:templates-and-audit/superseded-records-name-their-successor
  Scenario: A legit supersede stays clean
    Given an initialized v2 repository
    And an accepted ADR "0002" titled "Use synchronous payment retries"
    And an accepted ADR "0003" titled "Use idempotency keys with async backoff"
    When I run "adrkeep supersede 0002 0003 --json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 0

  @issue-119 @req:templates-and-audit/index-drift-is-audited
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

  @issue-119 @req:templates-and-audit/index-drift-is-audited
  Scenario: A repository without index.md has no index drift
    Given an isolated repository directory
    And an accepted ADR "0002" titled "Use synchronous payment retries"
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 0

  @issue-119 @req:templates-and-audit/index-drift-is-audited
  Scenario: An unreadable index.md is reported, not skipped
    Given an initialized v2 repository
    And file "docs/adr/index.md" holds invalid UTF-8
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR012"

  @issue-119 @req:templates-and-audit/accepted-records-are-immutable-against-a-base-ref
  Scenario: Editing an accepted ADR's decision in place fails against the base branch
    Given an initialized v2 repository
    And an empty git repository
    And an accepted ADR "0002" titled "Use synchronous payment retries"
    When I run "adrkeep index --json"
    And I commit all files on branch "main"
    And I create and checkout git branch "feature"
    Given file "docs/adr/0002-use-synchronous-payment-retries.md" containing:
      """
      ---
      status: accepted
      date: 2026-02-01
      ---

      # Use synchronous payment retries

      ## Context

      Architecture context.

      ## Decision

      A quietly different decision.

      ## Consequences

      Operational impact documented.
      """
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --base main --format json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR013"

  @issue-119 @req:templates-and-audit/accepted-records-are-immutable-against-a-base-ref
  Scenario: Deleting an accepted ADR fails against the base branch
    Given an initialized v2 repository
    And an empty git repository
    And an accepted ADR "0002" titled "Use synchronous payment retries"
    When I run "adrkeep index --json"
    And I commit all files on branch "main"
    And I create and checkout git branch "feature"
    And file "docs/adr/0002-use-synchronous-payment-retries.md" is deleted
    And I run "adrkeep index --json"
    And I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --base main --format json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR013"

  @issue-119 @req:templates-and-audit/accepted-records-are-immutable-against-a-base-ref
  Scenario: An accepted ADR with a non-ASCII filename is still checked against the base
    Given an initialized v2 repository
    And an empty git repository
    And file "docs/adr/0002-café.md" containing:
      """
      ---
      status: accepted
      date: 2026-01-01
      ---

      # Café

      ## Decision

      The original decision.
      """
    When I commit all files on branch "main"
    And I create and checkout git branch "feature"
    Given file "docs/adr/0002-café.md" containing:
      """
      ---
      status: accepted
      date: 2026-01-01
      ---

      # Café

      ## Decision

      A quietly different decision.
      """
    When I invoke the "adrkeep" entrypoint with args "audit --base main --format json"
    Then stderr or stdout reports rule "ADR013"

  @issue-119 @req:templates-and-audit/accepted-records-are-immutable-against-a-base-ref
  Scenario: A lifecycle supersede passes the base-branch check
    Given an initialized v2 repository
    And an empty git repository
    And an accepted ADR "0002" titled "Use synchronous payment retries"
    And an accepted ADR "0003" titled "Use idempotency keys with async backoff"
    When I run "adrkeep index --json"
    And I commit all files on branch "main"
    And I create and checkout git branch "feature"
    And I run "adrkeep supersede 0002 0003 --json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --base main --format json"
    Then the command exits with code 0

  @issue-119 @req:templates-and-audit/accepted-records-are-immutable-against-a-base-ref
  Scenario: An unknown base is a configuration error
    Given an initialized v2 repository
    And an empty git repository
    When I commit all files on branch "main"
    And I invoke the "adrkeep" entrypoint with args "audit --base no-such-branch --format json"
    Then the command exits with code 2
