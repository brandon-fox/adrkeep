@m3
Feature: Configurable ADR template with MADR 2, 3 and 4 archetypes
  In order to keep the ADR format a team already uses
  As a maintainer adopting adrkeep
  I want init to record a chosen template and the MADR archetypes to render, accept and audit cleanly

  @req:templates-and-audit/configurable-project-template
  Scenario: Init with a chosen template records it as the active archetype
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --template madr-4-minimal --json"
    Then the command exits with code 0
    And the file ".adr.toml" contains "madr-4-minimal"
    When I invoke the "adrkeep" entrypoint with args "templates list --json"
    Then the command exits with code 0
    And JSON path "data.6.name" equals string "madr-4-minimal"
    And JSON path "data.6.active" equals boolean true
    And JSON path "data.1.active" equals boolean false

  @req:templates-and-audit/configurable-project-template
  Scenario: Init with an unknown template fails before writing any file
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --template nope --json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "UNKNOWN_TEMPLATE"
    And file ".adr.toml" does not exist
    And file "docs/adr/index.md" does not exist

  @req:templates-and-audit/configurable-project-template
  Scenario: Init refuses to change the template of an already configured repository
    Given an initialized v2 repository
    When I invoke the "adrkeep" entrypoint with args "init --template madr-3 --json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "TEMPLATE_CONFLICT"

  @req:templates-and-audit/configurable-project-template
  Scenario: Init refuses a template it cannot record for Format v1
    Given an isolated repository directory
    When I invoke the "adrkeep" entrypoint with args "init --format v1 --template madr-3 --json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "TEMPLATE_UNSUPPORTED"
    And file "docs/adr/index.md" does not exist

  @req:templates-and-audit/madr-and-pyadr-built-in-archetypes
  Scenario Outline: Each MADR archetype renders, accepts and audits clean
    Given an isolated repository directory
    And a file "d.json" with contents:
      """
      {"title": "Use Postgres", "context": "We need a relational store.", "decision": "Chosen option: Postgres, because it fits.", "consequences": "Ops owns upgrades.", "options": ["Postgres", "MySQL"], "owners": ["@db-team"], "affects": ["d.json"]}
      """
    When I invoke the "adrkeep" entrypoint with args "init --template <template> --json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "propose --from-json d.json --json"
    Then the command exits with code 0
    And the file "docs/adr/XXXX-use-postgres.md" contains "archetype: <template>"
    And the file "docs/adr/XXXX-use-postgres.md" contains "## Considered Options"
    And the file "docs/adr/XXXX-use-postgres.md" contains "* MySQL"
    And the file "docs/adr/XXXX-use-postgres.md" contains "@db-team"
    And the file "docs/adr/XXXX-use-postgres.md" contains "d.json"
    When I invoke the "adrkeep" entrypoint with args "accept XXXX --json"
    Then the command exits with code 0
    When I run "adrkeep audit --deny-warnings --format json"
    Then the command exits with code 0

    Examples:
      | template       |
      | madr-2         |
      | madr-3         |
      | madr-4         |
      | madr-4-minimal |

  @req:templates-and-audit/madr-and-pyadr-built-in-archetypes
  Scenario: Unfilled MADR 4 placeholder is rejected by audit
    Given an initialized v2 repository
    And file "docs/adr/0001-unfilled.md" containing:
      """
      ---
      status: accepted
      date: 2026-12-12
      archetype: madr-4
      ---

      # {short title, representative of solved problem and found solution}

      ## Context and Problem Statement

      Real context.

      ## Considered Options

      * Option

      ## Decision Outcome

      Chosen option: "{title of option 1}", because reasons.
      """
    When I run "adrkeep audit --format json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR005"

  @req:templates-and-audit/madr-2-1-2-migration-target
  Scenario: Migrating MADR 2.1.2 records leaves the audit clean
    Given an isolated repository directory with file "docs/adr/0001-use-mysql.md" containing:
      """
      # Use MySQL

      * Status: accepted
      * Deciders: Alice
      * Date: 2026-02-15

      ## Context and Problem Statement

      We need a store.

      ## Decision Outcome

      Chosen option: "MySQL", because it fits.

      ### Positive Consequences

      * Familiar to the team
      """
    When I invoke the "adrkeep" entrypoint with args "migrate --all --json"
    Then the command exits with code 0
    And ADR "0001" has status "accepted" and frontmatter "archetype" equal to "madr-2"
    When I run "adrkeep audit --deny-warnings --format json"
    Then the command exits with code 0
