Feature: BOM files and MADR 3/4 statuses parse
  In order to adopt adrkeep on logs written by Windows editors and MADR 3/4
  As a team migrating a real repository
  I want these files accepted instead of failing ADR003

  Background:
    Given an initialized v2 repository

  @issue-80 @req:dual-parser/bom-and-madr-3-4-status-parsing
  Scenario: A UTF-8 BOM does not break either format and survives a lifecycle write
    Given file "docs/adr/0004-bom-v1.md" with a UTF-8 BOM containing:
      """
      # BOM v1

      * Status: accepted
      * Date: 2020-01-01

      ## Context and Problem Statement

      Windows editors write a BOM.

      ## Decision Outcome

      Accept it.
      """
    And file "docs/adr/0005-bom-v2.md" with a UTF-8 BOM containing:
      """
      ---
      status: accepted
      date: 2020-01-01
      ---

      # BOM v2

      ## Context

      Windows editors write a BOM.

      ## Decision

      Accept it.

      ## Consequences

      None.
      """
    When I invoke the "adrkeep" entrypoint with args "audit --format json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "deprecate 0005 --reason 'Old' --json"
    Then the command exits with code 0
    And file "docs/adr/0005-bom-v2.md" still starts with a UTF-8 BOM
    And ADR "0005" has status "deprecated" and format_version "v2_frontmatter"

  @issue-147 @req:dual-parser/bom-and-madr-3-4-status-parsing
  Scenario: Format v2 accepts MADR 3/4 status spellings
    Given file "docs/adr/0002-use-x.md" containing:
      """
      ---
      status: Accepted
      date: 2020-01-01
      ---

      # Use X

      ## Context

      C.

      ## Decision

      D.

      ## Consequences

      Q.
      """
    And file "docs/adr/0003-use-y.md" containing:
      """
      ---
      status: superseded by 0004
      date: 2020-01-01
      ---

      # Use Y

      ## Context

      C.

      ## Decision

      D.

      ## Consequences

      Q.
      """
    And file "docs/adr/0004-use-z.md" containing:
      """
      ---
      status: accepted
      date: 2020-01-02
      supersedes: ["0003"]
      ---

      # Use Z

      ## Context

      C.

      ## Decision

      D.

      ## Consequences

      Q.
      """
    When I invoke the "adrkeep" entrypoint with args "audit --format json"
    Then the command exits with code 0
    And ADR "0002" has status "accepted" and format_version "v2_frontmatter"
    And ADR "0003" has status "superseded" and frontmatter "superseded_by" equal to "0004"

  @issue-147 @req:dual-parser/bom-and-madr-3-4-status-parsing
  Scenario: A capitalized v2 status stays writable by lifecycle commands
    Given an initialized v2 repository
    And file "docs/adr/0002-old-way.md" containing:
      """
      ---
      status: Accepted
      date: 2026-01-01
      ---

      # Old way

      ## Context

      C.

      ## Decision

      D.

      ## Consequences

      E.
      """
    And an accepted ADR "0003" titled "New way"
    When I run "adrkeep supersede 0002 0003 --json"
    Then the command exits with code 0
    And ADR "0002" has status "superseded" and frontmatter "superseded_by" equal to "0003"
