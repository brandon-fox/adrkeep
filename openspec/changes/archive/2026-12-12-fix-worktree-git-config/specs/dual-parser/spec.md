## ADDED Requirements

### Requirement: git-adr config in worktrees and submodules
When `.git` is a `gitdir:` pointer file (worktree or submodule), config loading MUST read git-adr settings from the shared config under `commondir`, else from the gitdir's own `config`, without spawning git.

#### Scenario: Worktree
- **WHEN** `git config adr.records-dir decisions-x` is set in the main clone and `adrkeep config get records_dir` runs inside a linked worktree
- **THEN** it prints `decisions-x`
