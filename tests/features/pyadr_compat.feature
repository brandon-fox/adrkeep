@m2
Feature: Drop-in pyadr and git-adr compatibility on legacy repos
  In order to migrate company repositories off pyadr without rewriting history
  As a platform engineer running Python 3.12+
  I want legacy pyadr and git-adr commands to honor existing .adr configs and MADR 2.1.2 files

  @req:packaging-and-compat/drop-in-pyadr-and-git-adr-workflow-shims @req:lifecycle-graph/proposed-draft-promotion-and-rejection
  Scenario: Accepting a proposed legacy MADR 2.1.2 ADR via the pyadr shim
    Given an initialized git repository with branch "main"
    And a legacy ".adr" INI file configuring "records-dir = doc/decisions"
    And an accepted ADR "doc/decisions/0001-use-python.md" in MADR 2.1.2 format
    And a proposed ADR "doc/decisions/XXXX-replace-pyadr.md" in MADR 2.1.2 format
    When I invoke the binary as "pyadr" with args "accept"
    Then the command exits with code 0
    And file "doc/decisions/0002-replace-pyadr.md" exists
    And file "doc/decisions/XXXX-replace-pyadr.md" does not exist
    And file "doc/decisions/0002-replace-pyadr.md" preserves MADR 2.1.2 bullet metadata with status "accepted"

  @req:packaging-and-compat/drop-in-pyadr-and-git-adr-workflow-shims @req:templates-and-audit/schema-placeholder-ttl-and-pre-merge-rules
  Scenario: pyadr check-adr-repo allows XXXX drafts while git-adr pre-merge-checks blocks them
    Given a repository with a proposed ADR "docs/adr/XXXX-draft-decision.md"
    When I invoke the binary as "pyadr" with args "check-adr-repo"
    Then the command exits with code 0
    When I invoke the binary as "git-adr" with args "pre-merge-checks"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR006"

  @req:packaging-and-compat/drop-in-pyadr-and-git-adr-workflow-shims
  Scenario: pyadr audit honors explicit --pre-merge flag for ADR006 blocking
    Given a repository with a proposed ADR "docs/adr/XXXX-draft-decision.md"
    When I invoke the binary as "pyadr" with args "audit --pre-merge"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR006"

  # Issue #53
  @req:lifecycle-graph/proposed-draft-promotion-and-rejection
  Scenario: accept XXXX promotes the lone draft like pyadr
    Given an isolated repository directory with file "docs/adr/XXXX-use-d.md" containing:
      """
      # Use D

      * Status: proposed
      * Date: 2026-01-01

      ## Context

      body-of-d
      """
    When I invoke the binary as "pyadr" with args "accept XXXX"
    Then the command exits with code 0
    And file "docs/adr/0001-use-d.md" exists
    And file "docs/adr/XXXX-use-d.md" does not exist

  # Issue #52
  @req:dual-parser/format-preserving-atomic-writes
  Scenario: Accepting a v1 record leaves body bullets under a Setext heading untouched
    Given an isolated repository directory with file "docs/adr/0001-use-c.md" containing:
      """
      # Use C

      * Status: proposed
      * Date: 2026-01-01

      Context
      -------

      * Status: example in body
      """
    When I invoke the binary as "pyadr" with args "accept 0001"
    Then the command exits with code 0
    And the file "docs/adr/0001-use-c.md" contains "* Status: example in body"

  # Issue #51
  @req:lifecycle-graph/filename-sync-never-overwrites-another-file
  Scenario: Targeted sync-filename refuses to overwrite another ADR
    Given an isolated repository directory with file "docs/adr/XXXX-a.md" containing:
      """
      # B

      * Status: proposed
      * Date: 2026-01-01

      ## Context

      body-of-a
      """
    And file "docs/adr/XXXX-b.md" containing:
      """
      # A

      * Status: proposed
      * Date: 2026-01-01

      ## Context

      body-of-b
      """
    When I invoke the binary as "pyadr" with args "helper sync-filename docs/adr/XXXX-a.md"
    Then the command exits with non-zero code
    And the file "docs/adr/XXXX-b.md" contains "body-of-b"
    And the file "docs/adr/XXXX-a.md" contains "body-of-a"

  @req:packaging-and-compat/pyadr-global-options-are-accepted
  Scenario: pyadr and git-adr accept cleo global options before or after the command
    Given an initialized git repository with branch "main"
    When I invoke the binary as "pyadr" with args "init -n"
    Then the command exits with code 0
    And file "docs/adr/0000-record-architecture-decisions.md" exists
    When I invoke the binary as "pyadr" with args "-q -vvv new 'Use Postgres'"
    Then the command exits with code 0
    And file "docs/adr/XXXX-use-postgres.md" exists
    When I invoke the binary as "git-adr" with args "--no-ansi --ansi -v toc"
    Then the command exits with code 0
    When I invoke the binary as "pyadr" with args "check-adr-repo --no-interaction --quiet --verbose"
    Then the command exits with code 0

  @req:packaging-and-compat/pyadr-global-options-are-accepted
  Scenario: Global options after helper title text are not treated as title words
    Given an initialized git repository with branch "main"
    When I invoke the binary as "pyadr" with args "helper title-lowercase 'Use Postgres' --quiet -v"
    Then the command exits with code 0
    And stdout equals line "use postgres"
    When I invoke the binary as "pyadr" with args "helper title-slug Use Postgres -n --no-ansi"
    Then the command exits with code 0
    And stdout equals line "use-postgres"

  @issue-65 @req:packaging-and-compat/erasing-records-needs-a-pyadr-name-and-a-safe-target
  Scenario: init --force is refused for the native name
    Given a repository with a proposed ADR "docs/adr/XXXX-draft-decision.md"
    When I run "adrkeep init --force"
    Then the command exits with code 2
    And stderr contains "only for `pyadr` and `git-adr`"
    And file "docs/adr/XXXX-draft-decision.md" exists

  @issue-65 @req:packaging-and-compat/erasing-records-needs-a-pyadr-name-and-a-safe-target
  Scenario: init --force never erases the repository root
    Given an isolated repository directory with file ".adr" containing:
      """
      [adr]
      records-dir = .
      """
    And file "src/app.py" containing:
      """
      print("keep me")
      """
    When I run "pyadr init --force"
    Then the command exits with code 2
    And stderr contains "repository root"
    And file "src/app.py" exists

  @issue-65 @req:packaging-and-compat/erasing-records-needs-a-pyadr-name-and-a-safe-target
  Scenario: init --force checks its other options before erasing
    Given a repository with a proposed ADR "docs/adr/XXXX-draft-decision.md"
    When I run "pyadr init --force --template no-such-template"
    Then the command exits with code 2
    And file "docs/adr/XXXX-draft-decision.md" exists

  @issue-65 @req:packaging-and-compat/erasing-records-needs-a-pyadr-name-and-a-safe-target
  Scenario: git-adr init --force commits what it erased and never half runs
    Given an initialized git repository with branch "main"
    And file "docs/adr/0009-old-choice.md" containing:
      """
      # Old Choice

      * Status: accepted
      * Date: 2026-01-01
      """
    When I commit all files on branch "main"
    And I run "git-adr init --force"
    Then the command exits with code 0
    And git branch is "adr-init-repo"
    And git does not track "docs/adr/0009-old-choice.md"
    When I run git "checkout -q main"
    Then file "docs/adr/0009-old-choice.md" exists
    When I run "git-adr init --force"
    Then the command exits with code 2
    And stderr contains "`adr-init-repo` already exists"
    And file "docs/adr/0009-old-choice.md" exists

  @issue-65 @req:packaging-and-compat/drop-in-pyadr-and-git-adr-workflow-shims
  Scenario: git-adr init --adr-only-repo changes the commit prefix and is remembered
    Given an initialized git repository with branch "main"
    When I run "git-adr init --adr-only-repo"
    Then the command exits with code 0
    And git latest commit subject contains "feat(adr): initialise adr repository"
    And git has nothing staged
    When I run "git-adr config adr-only-repo"
    Then stdout equals line "adr-only-repo = true"

  @issue-196 @req:packaging-and-compat/recorded-pyadr-sessions-replay-identically
  Scenario: A helper refuses a file whose name and title disagree
    Given an isolated repository directory with file "docs/adr/XXXX-old-name.md" containing:
      """
      # New Name

      * Status: proposed
      * Date: 2026-01-01
      """
    When I run "git-adr helper commit-message docs/adr/XXXX-old-name.md"
    Then the command exits with code 2
    And stderr contains "correct title slug ('new-name')"
