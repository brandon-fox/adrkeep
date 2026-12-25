Feature: Audit only what a branch changed
  In order to turn the audit on in a repository with old findings
  As a maintainer
  I want pull requests checked for what they change, without hiding what they break

  Background:
    Given an initialized v2 repository
    And an empty git repository
    And file "docs/adr/0002-old-gap.md" containing:
      """
      ---
      status: accepted
      date: 2026-02-01
      ---

      # Old gap

      ## Context

      Written long ago.

      ## Decision

      ## Consequences

      Nobody filled the decision in.
      """
    When I run "adrkeep index"
    And I commit all files on branch "main"
    And I create and checkout git branch "feature"

  @issue-198 @req:templates-and-audit/audit-can-be-limited-to-changed-files
  Scenario: Old findings do not block a new pull request
    Given an accepted ADR "0003" titled "Use Größe units"
    When I run "adrkeep index"
    And I commit all files on branch "feature"
    And I run "adrkeep audit --base main --json"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR015"
    When I run "adrkeep audit --base main --changed-only --json"
    Then the command exits with code 0
    And JSON path "data.unchanged_count" equals integer 1
    When I run "adrkeep audit --base main --changed-only"
    Then stdout contains "1 finding(s) in files unchanged since the base ref are not shown."

  @issue-198 @req:templates-and-audit/audit-can-be-limited-to-changed-files
  Scenario Outline: A finding in a changed file with a <kind> name is reported
    Given file "docs/adr/<file>" containing:
      """
      ---
      status: accepted
      date: 2026-02-01
      ---

      # <title>

      ## Context

      New.

      ## Decision

      ## Consequences

      Also not filled in.
      """
    When I run "adrkeep index"
    And I run "adrkeep audit --base main --changed-only"
    Then the command exits with code 1
    And stdout contains "docs/adr/<file>"

    Examples:
      | kind      | file             | title   |
      | plain     | 0003-new-gap.md  | New gap |
      | non-ASCII | 0003-nové-gap.md | Nové gap |

  @issue-198 @req:templates-and-audit/audit-can-be-limited-to-changed-files
  Scenario: A break in an unchanged record still fails
    Given an accepted ADR "0002" titled "Reused number"
    When I run "adrkeep audit --base main --changed-only"
    Then the command exits with code 1
    And stderr or stdout reports rule "ADR001"

  @issue-198 @req:templates-and-audit/audit-can-be-limited-to-changed-files
  Scenario: Changed files need something to compare with
    When I run "adrkeep audit --changed-only"
    Then the command exits with code 2
    When I run "adrkeep audit --base main --changed-only --fix"
    Then the command exits with code 2

  @issue-198 @req:templates-and-audit/audit-can-be-limited-to-changed-files
  Scenario: Deleting a cited record is reported in the unchanged source file
    Given an accepted ADR "0003" titled "Use Redis"
    And file "src/cache.py" containing:
      """
      # See ADR-0003 for why this is Redis.
      """
    When I run "adrkeep index"
    And I commit all files on branch "feature"
    And I create and checkout git branch "cleanup"
    And I run git "rm -q docs/adr/0003-use-redis.md"
    And I run "adrkeep audit --base feature --changed-only"
    Then stdout contains "warning [ADR011] src/cache.py:1"

  @issue-198 @req:templates-and-audit/audit-can-be-limited-to-changed-files
  Scenario Outline: A changed <kind> audits every record
    Given file "<file>" containing:
      """
      # changed
      """
    When I run "adrkeep audit --base main --changed-only"
    Then the command exits with code 1
    And stdout contains "docs/adr/0002-old-gap.md"

    Examples:
      | kind     | file                                     |
      | config   | .adr.toml                                |
      | template | docs/adr/.templates/default/template.md.j2 |
