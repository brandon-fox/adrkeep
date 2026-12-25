Feature: Decision impact
  In order to know what a decision governs before changing it
  As a developer or agent
  I want each decision's matched files, citing comments and current successor

  Background:
    Given an initialized v2 repository
    And file "docs/adr/0002-pool-per-request.md" containing:
      """
      ---
      status: superseded
      date: 2026-01-01
      superseded_by: "0003"
      affects:
      - src/db/**
      ---

      # Pool per request
      """
    And file "docs/adr/0003-shared-pool.md" containing:
      """
      ---
      status: accepted
      date: 2026-02-01
      supersedes:
      - "0002"
      affects:
      - src/db/**
      ---

      # Shared pool
      """
    And file "src/db/pool.rs" containing:
      """
      // Shared pool, see ADR-0003.
      pub fn pool() {}
      """
    And file "src/db/conn.rs" containing:
      """
      pub fn conn() {}
      """

  @issue-99 @req:lifecycle-graph/decision-impact
  Scenario: A decision shows its impact
    When I invoke the "adrkeep" entrypoint with args "inspect 0003 --impact --json"
    Then the command exits with code 0
    And JSON path "data.globs.0.glob" equals string "src/db/**"
    And JSON path "data.globs.0.matched_files" equals integer 2
    And JSON path "data.citations.0.path" equals string "src/db/pool.rs"
    And JSON path "data.citations.0.line" equals integer 1

  @issue-99 @req:lifecycle-graph/decision-impact
  Scenario: Superseded decisions point forward
    When I invoke the "adrkeep" entrypoint with args "inspect 0002 --impact --json"
    Then the command exits with code 0
    And JSON path "data.governed_by.id" equals string "0003"
    And JSON path "data.governed_by.status" equals string "accepted"

  @issue-99 @req:lifecycle-graph/decision-impact
  Scenario: Impact prints a readable summary
    When I invoke the "adrkeep" entrypoint with args "inspect 0002 --impact"
    Then the command exits with code 0
    And stdout contains "Governed now by 0003 (accepted): Shared pool"
    And stdout contains "affects src/db/** -> 2 file(s)"

  @issue-99 @req:lifecycle-graph/impact-never-hides-what-it-did-not-scan
  Scenario: The audit toggle does not hide citations
    Given file ".adr.toml" containing:
      """
      records_dir = "docs/adr"

      [audit]
      scan_code_refs = false
      """
    When I run "adrkeep config get scan_code_refs"
    Then stdout equals line "false"
    When I run "adrkeep inspect 0003 --impact --json"
    Then the command exits with code 0
    And JSON path "data.citations.0.path" equals string "src/db/pool.rs"
