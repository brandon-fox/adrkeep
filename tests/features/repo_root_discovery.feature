Feature: Repository root discovery
  In order to run adrkeep from anywhere in a repository
  As a developer working in a subfolder
  I want commands to use the git top-level unless told otherwise

  @issue-105 @req:dual-parser/repository-root-discovery
  Scenario: Commands find the repository root from a subfolder
    Given an initialized git repository with branch "main"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I change into directory "src/m1"
    And I invoke the "adrkeep" entrypoint with args "propose 'From subdir' --json"
    Then the command exits with code 0
    And file "docs/adr/XXXX-from-subdir.md" exists
    And file "src/m1/docs/adr/XXXX-from-subdir.md" does not exist

  @issue-105 @req:dual-parser/repository-root-discovery
  Scenario: An explicit repository root wins over discovery
    Given an initialized git repository with branch "main"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I change into directory "src/m1"
    And I invoke the "adrkeep" entrypoint with args "--repo-root . init --format v2 --json"
    Then the command exits with code 0
    And file "src/m1/docs/adr/0000-record-architecture-decisions.md" exists

  @issue-105 @req:dual-parser/repository-root-discovery
  Scenario: A package with its own pyproject settings inside a larger repository keeps its root
    Given an initialized git repository with branch "main"
    And file "pkg/pyproject.toml" containing:
      """
      [tool.adr]
      records_dir = "decisions"
      """
    When I change into directory "pkg/src"
    And I invoke the "adrkeep" entrypoint with args "propose 'In package' --json"
    Then the command exits with code 0
    And file "pkg/decisions/XXXX-in-package.md" exists

  @issue-105 @req:dual-parser/repository-root-discovery
  Scenario: A nested .adr.toml between the subfolder and the git root wins
    Given an initialized git repository with branch "main"
    And file "svc/.adr.toml" containing:
      """
      records_dir = "adr"
      """
    When I change into directory "svc/deep/er"
    And I invoke the "adrkeep" entrypoint with args "propose 'In service' --json"
    Then the command exits with code 0
    And file "svc/adr/XXXX-in-service.md" exists
