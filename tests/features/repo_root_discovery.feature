Feature: Repository root discovery
  In order to run adrkeep from anywhere in a repository
  As a developer working in a subfolder
  I want commands to use the git top-level unless told otherwise

  @issue-105
  Scenario: Commands find the repository root from a subfolder
    Given an initialized git repository with branch "main"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I change into directory "src/m1"
    And I invoke the "adrkeep" entrypoint with args "propose 'From subdir' --json"
    Then the command exits with code 0
    And file "docs/adr/XXXX-from-subdir.md" exists
    And file "src/m1/docs/adr/XXXX-from-subdir.md" does not exist

  @issue-105
  Scenario: An explicit repository root wins over discovery
    Given an initialized git repository with branch "main"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I change into directory "src/m1"
    And I invoke the "adrkeep" entrypoint with args "--repo-root . init --format v2 --json"
    Then the command exits with code 0
    And file "src/m1/docs/adr/0000-record-architecture-decisions.md" exists
