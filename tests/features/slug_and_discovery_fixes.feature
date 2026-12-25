Feature: Slugs and discovery fit real ADR logs
  In order to adopt adrkeep on numbered, non-English and template-carrying logs
  As a team migrating a real repository
  I want no false ADR002/ADR003 and pyadr-equal slugs

  Background:
    Given an initialized v2 repository

  @issue-148 @req:templates-and-audit/slug-drift-ignores-numbered-h1-prefixes
  Scenario: Numbered H1 prefixes are not slug drift
    Given file "docs/adr/0002-use-x.md" containing:
      """
      ---
      status: accepted
      date: 2020-01-01
      ---

      # ADR-0002: Use X

      ## Context

      C.

      ## Decision

      D.

      ## Consequences

      Q.
      """
    And file "docs/adr/0003-use-y.md" containing:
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
    And file "docs/adr/0002-use-x.md" exists
    And file "docs/adr/0003-use-y.md" exists

  @issue-149 @req:dual-parser/non-latin-titles-transliterate @req:dual-parser/idempotent-unicode-slugification
  Scenario Outline: Non-Latin titles get the same transliterated slug as pyadr
    When I invoke the "adrkeep" entrypoint with args "propose '<title>' --json"
    Then the command exits with code 0
    And file "docs/adr/XXXX-<slug>.md" exists

    Examples:
      | title      | slug              |
      | 数据库选择 | shu-ju-ku-xuan-ze |
      | Привет мир | privet-mir        |

  @issue-145 @req:dual-parser/helper-files-are-not-records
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
