Feature: Real-world ADR repositories parse and audit cleanly
  In order to adopt adrkeep on existing pyadr, MADR 3/4 and non-English ADR logs
  As a team migrating a real repository
  I want common file shapes accepted instead of failing ADR003, ADR002 or ADR009

  Background:
    Given an initialized v2 repository

  @issue-80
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

  @issue-147
  Scenario: Format v2 accepts MADR 3/4 status spellings
    Given file "docs/adr/0001-use-x.md" containing:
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
    And file "docs/adr/0002-use-y.md" containing:
      """
      ---
      status: superseded by 0003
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
    And file "docs/adr/0003-use-z.md" containing:
      """
      ---
      status: accepted
      date: 2020-01-02
      supersedes: ["0002"]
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
    And ADR "0001" has status "accepted" and format_version "v2_frontmatter"
    And ADR "0002" has status "superseded" and frontmatter "superseded_by" equal to "0003"

  @issue-148
  Scenario: Numbered H1 prefixes are not slug drift
    Given file "docs/adr/0001-use-x.md" containing:
      """
      ---
      status: accepted
      date: 2020-01-01
      ---

      # ADR-0001: Use X

      ## Context

      C.

      ## Decision

      D.

      ## Consequences

      Q.
      """
    And file "docs/adr/0002-use-y.md" containing:
      """
      # 2. Use Y

      * Status: accepted
      * Date: 2020-01-01

      ## Context and Problem Statement

      C.

      ## Decision Outcome

      D.
      """
    When I invoke the "adrkeep" entrypoint with args "audit --format json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "sync --json"
    Then the command exits with code 0
    And file "docs/adr/0001-use-x.md" exists
    And file "docs/adr/0002-use-y.md" exists

  @issue-145
  Scenario: Helper files next to records are ignored
    Given file "docs/adr/adr-template.md" containing:
      """
      ---
      status: {proposed | accepted}
      ---

      # {short title}
      """
    And file "docs/adr/TOC.md" containing:
      """
      * [ADR-0000](0000-record-architecture-decisions.md)
      """
    When I invoke the "adrkeep" entrypoint with args "audit --format json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "list --json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "index --json"
    Then the command exits with code 0

  @issue-149
  Scenario Outline: Non-Latin titles get the same transliterated slug as pyadr
    When I invoke the "adrkeep" entrypoint with args "propose '<title>' --json"
    Then the command exits with code 0
    And file "docs/adr/XXXX-<slug>.md" exists

    Examples:
      | title      | slug              |
      | 数据库选择 | shu-ju-ku-xuan-ze |
      | Привет мир | privet-mir        |

  @issue-78
  Scenario: A one-sided MADR 2 "superseded by" passes like pyadr
    Given file "docs/adr/0001-old-way.md" containing:
      """
      # Old way

      * Status: superseded by [ADR-0002](0002-new-way.md)
      * Date: 2020-01-01

      ## Context and Problem Statement

      C.

      ## Decision Outcome

      D.
      """
    And file "docs/adr/0002-new-way.md" containing:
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
