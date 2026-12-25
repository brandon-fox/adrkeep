Feature: propose --branch works on repositories whose default branch is not main
  In order to use the git-adr branch flow in older pyadr repositories
  As a developer on a master-only repository
  I want the ADR branch cut from the real default branch when none is configured

  @issue-57 @req:packaging-and-compat/propose-branch-finds-the-default-branch
  Scenario: A master-only repository without config
    Given an initialized git repository with branch "master"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I commit all files with message "chore: base"
    And I invoke the "adrkeep" entrypoint with args "propose 'Use X' --branch --json"
    Then the command exits with code 0
    And git branch is "adr/propose-use-x"
