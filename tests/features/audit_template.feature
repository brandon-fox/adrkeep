@m3
Feature: Audit enforces the template decision and empty-section rules
  In order to trust that every accepted ADR was written under the recorded template
  As a maintainer gating merges on adrkeep audit
  I want drift from the template ADR and unwritten sections to fail the audit

  @req:templates-and-audit/template-decision-consistency-adr014
  Scenario: Config edited without a decision is reported
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --json"
    And I invoke the "adrkeep" entrypoint with args "config set default_archetype madr-3"
    And I invoke the "adrkeep" entrypoint with args "audit"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR014"

  @req:templates-and-audit/template-decision-consistency-adr014
  Scenario: A repository with no template ADR stays green
    Given an isolated repository directory
    When I invoke the "pyadr" entrypoint with args "init"
    And I invoke the "adrkeep" entrypoint with args "audit --deny-warnings --json"
    Then the command exits with code 0
    And JSON path "data.template_decision" is null

  @req:templates-and-audit/template-decision-consistency-adr014 @req:templates-and-audit/records-follow-the-template-in-force
  Scenario: The first template ADR turns enforcement on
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
    When I invoke the "adrkeep" entrypoint with args "init"
    And I invoke the "adrkeep" entrypoint with args "audit --deny-warnings"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "propose --type template-decision --template madr-4"
    And I invoke the "adrkeep" entrypoint with args "accept"
    And I invoke the "adrkeep" entrypoint with args "audit --deny-warnings --json"
    Then the command exits with code 0
    And JSON path "data.template_decision" equals string "madr-4"
    When I invoke the "adrkeep" entrypoint with args "config set default_archetype default"
    And I invoke the "adrkeep" entrypoint with args "audit"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR014"

  @req:templates-and-audit/template-decision-consistency-adr014
  Scenario: Two live template ADRs are reported
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --json"
    And a file "docs/adr/0002-use-default-again.md" with contents:
      """
      ---
      status: accepted
      date: 2026-12-13
      archetype: template-decision
      decides: template
      template: default
      ---

      # Use default again

      ## Context

      A second record names the template.

      ## Decision

      Use default.

      ## Consequences

      Two records are live.
      """
    And I invoke the "adrkeep" entrypoint with args "audit"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR014"

  @req:templates-and-audit/template-decision-consistency-adr014
  Scenario: A template ADR naming an unknown archetype is reported
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --json"
    And a file "docs/adr/0001-use-default-as-the-adr-template.md" with contents:
      """
      ---
      status: accepted
      date: 2026-12-13
      archetype: template-decision
      decides: template
      template: nope
      ---

      # Use default as the ADR template

      ## Context

      The template is named.

      ## Decision

      Use nope.

      ## Consequences

      Nothing resolves it.
      """
    And I invoke the "adrkeep" entrypoint with args "audit"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR014"

  @req:templates-and-audit/empty-required-sections-adr015
  Scenario: An empty Decision section fails
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --json"
    And a file "docs/adr/0007-keep-queues.md" with contents:
      """
      ---
      status: accepted
      date: 2026-12-13
      archetype: default
      ---

      # Keep queues

      ## Context

      Work arrives in bursts.

      ## Decision

      ## Consequences

      Queues stay.
      """
    And I invoke the "adrkeep" entrypoint with args "audit"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR015"

  @req:templates-and-audit/records-follow-the-template-in-force
  Scenario: A record written before a template switch keeps its template
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --json"
    And a file "docs/adr/0002-keep-queues.md" with contents:
      """
      ---
      status: accepted
      date: 2026-12-13
      archetype: default
      ---

      # Keep queues

      ## Context

      Work arrives in bursts.

      ## Decision

      Keep the queues.

      ## Consequences

      Queues stay.
      """
    And I invoke the "adrkeep" entrypoint with args "propose --type template-decision --template madr-4"
    And I invoke the "adrkeep" entrypoint with args "accept"
    And I invoke the "adrkeep" entrypoint with args "audit --deny-warnings"
    Then the command exits with code 0

  @req:templates-and-audit/records-follow-the-template-in-force
  Scenario: A draft accepted after a switch must follow the new template
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --json"
    And I invoke the "adrkeep" entrypoint with args "propose 'Late decision' --json"
    And I invoke the "adrkeep" entrypoint with args "propose --type template-decision --template madr-4"
    And I invoke the "adrkeep" entrypoint with args "accept XXXX-use-madr-4-as-the-adr-template"
    And I invoke the "adrkeep" entrypoint with args "accept XXXX-late-decision"
    And I invoke the "adrkeep" entrypoint with args "audit"
    Then the command exits with code 1
    And stdout contains "template decision 0002 names 'madr-4'"
