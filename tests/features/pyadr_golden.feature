Feature: The pyadr and git-adr commands do what pyadr 0.19.0 does
  In order to swap pyadr for adrkeep without touching scripts, hooks or records
  As a platform engineer
  I want every pyadr command and option to leave the same files, output and commits behind

  @issue-65 @issue-196 @req:packaging-and-compat/recorded-pyadr-sessions-replay-identically
  Scenario Outline: Replaying the recorded <session> session
    Given the pyadr 0.19.0 recording of the "<session>" session
    When adrkeep replays the session
    Then every command succeeds or fails as pyadr did
    And helper and config output is identical
    And the same records, index entries and settings are on disk after every command
    And git has the same branch, commit message and committed files after every command

    Examples:
      | session       |
      | existing-repo |
      | sync-filename |
      | init-force    |
      | git-workflow  |
      | git-init      |
