Feature: Audit gate tells the truth
  In order to trust a green audit in CI
  As a CI owner
  I want sequential proposals accepted and a missing records directory refused

  @issue-146 @req:templates-and-audit/adr002-honors-the-sequential-id-strategy
  Scenario: A sequential proposal passes audit but is still blocked by the merge gate
    Given an initialized v2 repository
    When I invoke the "adrkeep" entrypoint with args "config set id_strategy sequential"
    And I invoke the "adrkeep" entrypoint with args "propose 'Seq one' --json"
    Then the command exits with code 0
    And file "docs/adr/0002-seq-one.md" exists
    When I invoke the "adrkeep" entrypoint with args "audit --format json"
    Then the command exits with code 0
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --format json"
    Then the command exits with code 1

  @issue-104 @req:templates-and-audit/audit-refuses-a-missing-records-directory
  Scenario: Audit refuses a records directory that does not exist
    Given an isolated repository directory with file ".adr.toml" containing:
      """
      records_dir = "docs/adr"
      """
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --deny-warnings --format json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "CONFIG_ERROR"

  @issue-104 @req:templates-and-audit/audit-refuses-a-missing-records-directory
  Scenario: Audit under the pyadr compatibility mode keeps pyadr's behaviour for a missing directory
    Given an isolated repository directory with file ".adr.toml" containing:
      """
      records_dir = "docs/adr"
      """
    When I invoke the "adrkeep" entrypoint with args "audit --compat-pyadr"
    Then the command exits with code 0

  @issue-104 @req:templates-and-audit/audit-refuses-a-missing-records-directory
  Scenario: An existing but empty records directory still passes
    Given an isolated repository directory with file "docs/adr/.gitkeep" containing:
      """
      """
    When I invoke the "adrkeep" entrypoint with args "audit --pre-merge --format json"
    Then the command exits with code 0
