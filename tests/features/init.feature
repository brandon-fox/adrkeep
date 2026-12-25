@m3
Feature: Axiomatic init records the decision to use ADRs and the chosen template
  In order to trust that every ADR was written under a recorded template
  As a maintainer starting a governed repository
  I want init to lay down two accepted ADRs and template changes to be ADRs

  @req:lifecycle-graph/axiomatic-init
  Scenario: Fresh init lays down both axioms
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --template madr-4 --json"
    Then the command exits with code 0
    And file "docs/adr/0000-record-architecture-decisions.md" exists
    And file "docs/adr/0001-use-madr-4-as-the-adr-template.md" exists
    And the file "docs/adr/0001-use-madr-4-as-the-adr-template.md" contains "status: accepted"
    And the file "docs/adr/0001-use-madr-4-as-the-adr-template.md" contains "decides: template"
    And the file "docs/adr/0001-use-madr-4-as-the-adr-template.md" contains "template: madr-4"
    When I invoke the "adrkeep" entrypoint with args "audit --deny-warnings --format json"
    Then the command exits with code 0

  @req:lifecycle-graph/axiomatic-init
  Scenario Outline: Every built-in template initializes to a clean audit
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --template <template> --json"
    Then the command exits with code 0
    And file "docs/adr/0001-use-<template>-as-the-adr-template.md" exists
    When I invoke the "adrkeep" entrypoint with args "audit --deny-warnings --format json"
    Then the command exits with code 0

    Examples:
      | template       |
      | default        |
      | madr-2         |
      | madr-3         |
      | madr-4         |
      | madr-4-minimal |

  @req:lifecycle-graph/axiomatic-init
  Scenario: Running init again changes nothing
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --json"
    And I invoke the "adrkeep" entrypoint with args "init --json"
    Then the command exits with code 0
    And file "docs/adr/0002-use-default-as-the-adr-template.md" does not exist
    And file "docs/adr/0001-use-default-as-the-adr-template.md" exists

  @req:lifecycle-graph/axiomatic-init
  Scenario: Init on an existing log never renumbers
    Given an isolated repository directory with file "docs/adr/0003-keep-postgres.md" containing:
      """
      ---
      status: accepted
      date: 2026-01-01
      ---

      # Keep Postgres

      ## Context

      The team already runs Postgres.

      ## Decision

      Keep Postgres.

      ## Consequences

      No migration cost.
      """
    When I invoke the "adrkeep" entrypoint with args "init --json"
    Then the command exits with code 0
    And file "docs/adr/0001-use-default-as-the-adr-template.md" does not exist
    And file "docs/adr/0003-keep-postgres.md" exists

  @req:lifecycle-graph/axiomatic-init
  Scenario: pyadr persona init stays pyadr compatible
    Given an isolated repository directory
    When I invoke the "pyadr" entrypoint with args "init"
    Then the command exits with code 0
    And file "docs/adr/0000-record-architecture-decisions.md" preserves MADR 2.1.2 bullet metadata with status "accepted"
    And file "docs/adr/template.md" exists
    And file ".adr.toml" does not exist
    And file "docs/adr/0001-use-default-as-the-adr-template.md" does not exist

  @req:lifecycle-graph/template-changes-are-decisions
  Scenario: Switching template is an ADR that supersedes the previous one
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --template madr-4 --json"
    And I invoke the "adrkeep" entrypoint with args "propose --type template-decision --template madr-4-minimal --json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "accept --json"
    Then the command exits with code 0
    And the file ".adr.toml" contains "madr-4-minimal"
    And ADR "0001" has status "superseded" and frontmatter "superseded_by" equal to "0002"
    And ADR "0002" has status "accepted" and frontmatter "supersedes" containing "0001"
    When I invoke the "adrkeep" entrypoint with args "audit --deny-warnings --format json"
    Then the command exits with code 0

  @req:lifecycle-graph/template-changes-are-decisions
  Scenario: A template decision needs a known template
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --json"
    And I invoke the "adrkeep" entrypoint with args "propose --type template-decision --template nope --json"
    Then the command exits with non-zero code
    And file "docs/adr/XXXX-use-nope-as-the-adr-template.md" does not exist

  @req:lifecycle-graph/template-changes-are-decisions
  Scenario: Re-running accept completes an interrupted template switch
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --template madr-4 --json"
    And a file "docs/adr/0002-use-madr-4-minimal-as-the-adr-template.md" with contents:
      """
      ---
      status: accepted
      date: 2026-12-13
      archetype: template-decision
      decides: template
      template: madr-4-minimal
      ---

      # Use madr-4-minimal as the ADR template

      ## Context

      Every ADR in this repository follows one template, and this record names it (madr-4-minimal).

      ## Decision

      Use the `madr-4-minimal` template for new ADRs.

      ## Consequences

      New ADRs are validated against this template.
      """
    And I invoke the "adrkeep" entrypoint with args "accept --json"
    Then the command exits with code 0
    And the file ".adr.toml" contains "madr-4-minimal"
    And ADR "0001" has status "superseded" and frontmatter "superseded_by" equal to "0002"
