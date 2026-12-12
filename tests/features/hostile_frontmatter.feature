Feature: Hostile frontmatter cannot stall adrkeep
  In order to keep pre-commit hooks and CI fast on any input
  As a CI owner
  I want oversized or deeply nested frontmatter refused before parsing

  @issue-74
  Scenario: Deeply nested frontmatter fails ADR003 instead of hanging
    Given an initialized v2 repository
    And file "docs/adr/0002-deep.md" with frontmatter nested 100000 levels deep
    When I invoke the "adrkeep" entrypoint with args "audit --format json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR003"
