Feature: commit stays scoped to ADR files
  In order to avoid committing unrelated or secret files
  As a developer
  I want adrkeep commit to stage and commit only the ADR paths I name

  @issue-77 @req:packaging-and-compat/commit-is-scoped-to-literal-adr-paths
  Scenario: commit refuses pathspec magic and leaves other staged files alone
    Given an initialized git repository with branch "main"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I commit all files with message "chore: base"
    And a file "secrets.env" with contents:
      """
      sensitive
      """
    And I invoke the "adrkeep" entrypoint with args "commit propose ':(top)*' --json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "INVALID_INPUT"
    Given a file "notes.txt" with contents:
      """
      unrelated
      """
    And file "notes.txt" is staged in git
    When I invoke the "adrkeep" entrypoint with args "propose 'Scoped' --json"
    And I invoke the "adrkeep" entrypoint with args "commit propose docs/adr/XXXX-scoped.md --json"
    Then the command exits with code 0
    And git latest commit does not include "notes.txt"
    And git still has "notes.txt" staged

  @issue-77 @req:packaging-and-compat/commit-is-scoped-to-literal-adr-paths
  Scenario: accept --commit commits both sides of the draft rename
    Given an initialized git repository with branch "main"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I invoke the "adrkeep" entrypoint with args "propose 'Renamed' --json"
    And I commit all files with message "chore: base"
    And I invoke the "adrkeep" entrypoint with args "accept XXXX-renamed --commit --json"
    Then the command exits with code 0
    And git has nothing staged

  @issue-77 @req:packaging-and-compat/commit-is-scoped-to-literal-adr-paths
  Scenario: commit accepts a ./ path inside records_dir and refuses one outside it
    Given an initialized git repository with branch "main"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I commit all files with message "chore: base"
    And I invoke the "adrkeep" entrypoint with args "propose 'Dotted' --json"
    And I invoke the "adrkeep" entrypoint with args "commit propose ./docs --json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "INVALID_INPUT"
    When I invoke the "adrkeep" entrypoint with args "commit propose ./docs/adr/XXXX-dotted.md --json"
    Then the command exits with code 0
    And git has nothing staged

  @issue-77 @req:packaging-and-compat/commit-is-scoped-to-literal-adr-paths
  Scenario: --commit with --no-stage is refused instead of staging anyway
    Given an initialized git repository with branch "main"
    When I invoke the "adrkeep" entrypoint with args "init --format v2 --json"
    And I invoke the "adrkeep" entrypoint with args "propose 'Unstaged' --json"
    And I commit all files with message "chore: base"
    And I invoke the "adrkeep" entrypoint with args "accept XXXX-unstaged --commit --no-stage --json"
    Then the command exits with code 2
    And the JSON diagnostics contain code "INVALID_INPUT"
