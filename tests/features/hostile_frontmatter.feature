Feature: Hostile frontmatter cannot stall adrkeep
  In order to keep pre-commit hooks and CI fast on any input
  As a CI owner
  I want oversized or deeply nested frontmatter refused before parsing

  @issue-74 @req:dual-parser/frontmatter-size-and-depth-limits
  Scenario: Deeply nested frontmatter fails ADR003 instead of hanging
    Given an initialized v2 repository
    And file "docs/adr/0002-deep.md" with frontmatter nested 100000 levels deep
    When I invoke the "adrkeep" entrypoint with args "audit --format json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR003"

  @issue-74 @req:dual-parser/frontmatter-size-and-depth-limits
  Scenario: Quoted closing brackets do not hide deep nesting
    Given an initialized v2 repository
    And file "docs/adr/0002-deep.md" with frontmatter nested 100 levels deep behind quoted closers
    When I invoke the "adrkeep" entrypoint with args "audit --format json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR003"

  @issue-74 @req:dual-parser/frontmatter-size-and-depth-limits
  Scenario: Brackets inside quoted values and comments are not nesting
    Given an initialized v2 repository
    And file "docs/adr/0002-brackets.md" with 100 brackets inside a quoted value and a comment
    When I invoke the "adrkeep" entrypoint with args "list --json"
    Then the command exits with code 0
