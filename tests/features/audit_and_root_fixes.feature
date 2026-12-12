Feature: Audit and repository-root fixes
  In order to trust the audit gate and run adrkeep from anywhere in a repository
  As a CI owner and a developer working in a subfolder
  I want a missing records directory and sequential proposals handled honestly

  @issue-146
  Scenario: A sequential proposal passes audit but is still blocked by the merge gate
    Given an initialized v2 repository
    When I invoke the "adrkeep" entrypoint with args "config set id_strategy sequential"
    And I invoke the "adrkeep" entrypoint with args "propose 'Seq one' --json"
    Then the command exits with code 0
    And file "docs/adr/0001-seq-one.md" exists
    When I invoke the "adrkeep" entrypoint with args "audit --format json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --format json"
    Then the command exits with code 1

  @issue-104
  Scenario: Audit refuses a records directory that does not exist
    Given an isolated repository directory with file ".adr.toml" containing:
      """
      records_dir = "docs/adr"
      """
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "CONFIG_ERROR"

  @issue-104
  Scenario: Audit under the pyadr compatibility mode keeps pyadr's behaviour for a missing directory
    Given an isolated repository directory with file ".adr.toml" containing:
      """
      records_dir = "docs/adr"
      """
    When I invoke the "adrkeep" entrypoint with args "audit --compat-pyadr"
    Then the command exits with code 0

  @issue-104
  Scenario: An existing but empty records directory still passes
    Given an isolated repository directory with file "docs/adr/.gitkeep" containing:
      """
      """
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --format json"
    Then the command exits with code 0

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
