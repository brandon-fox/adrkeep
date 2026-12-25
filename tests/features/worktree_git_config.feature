Feature: git-adr settings apply in worktrees
  In order to use git worktrees with git-adr configuration
  As a developer
  I want adrkeep to read the shared git config from a worktree

  @issue-81 @req:dual-parser/git-adr-config-in-worktrees-and-submodules
  Scenario: records-dir set with git config is honoured in a worktree
    Given an initialized git repository with branch "main"
    And a file "README.md" with contents:
      """
      x
      """
    When I commit all files with message "chore: base"
    And I run git "config adr.records-dir decisions-x"
    And I run git "worktree add -q wt -b wt"
    And I change into directory "wt"
    And I invoke the "adrkeep" entrypoint with args "config get records_dir"
    Then the command exits with code 0
    And stdout equals line "decisions-x"
