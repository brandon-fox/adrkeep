Feature: GitHub Action
  In order to review decisions where the code is reviewed
  As a maintainer
  I want the action to audit pull requests and keep one comment that lists the decisions

  Background:
    Given an initialized v2 repository
    And an accepted ADR "0042" affecting "src/payments/**"
    And a pull request that changes "src/payments/retry.py"

  @req:packaging-and-compat/github-action-audits-pull-requests
  Scenario: A pull request is compared with its base
    When the GitHub Action runs with "ADRKEEP_CHANGED_ONLY=true ADRKEEP_DENY_WARNINGS=true"
    Then the action ran "audit --format github --pre-merge --base origin/main --changed-only --deny-warnings"
    And the command exits with code 0

  @req:packaging-and-compat/github-action-audits-pull-requests
  Scenario: A push audits everything
    When the GitHub Action runs with "GITHUB_BASE_REF= ADRKEEP_CHANGED_ONLY=true"
    Then the action ran "audit --format github"

  @req:packaging-and-compat/github-action-audits-pull-requests
  Scenario: A shallow checkout stops before anything is installed
    When the GitHub Action runs with "GITHUB_BASE_REF=no-such-branch"
    Then the command exits with code 2
    And stderr contains "fetch-depth: 0"
    And the action installed nothing

  @req:packaging-and-compat/github-action-audits-pull-requests
  Scenario Outline: The package input wins over the version
    When the GitHub Action runs with "<settings>"
    Then the action installed "<package>"

    Examples:
      | settings                                    | package        |
      | ADRKEEP_VERSION=1.2.3 ADRKEEP_PACKAGE=      | adrkeep==1.2.3 |
      | ADRKEEP_VERSION=1.2.3 ADRKEEP_PACKAGE=a.whl | a.whl          |

  @req:packaging-and-compat/github-action-keeps-one-decisions-comment
  Scenario: The first run posts the comment
    When the GitHub Action runs with "ADRKEEP_COMMENT=true"
    Then the action sent "POST repos/o/r/issues/7/comments" listing "0042"

  @req:packaging-and-compat/github-action-keeps-one-decisions-comment
  Scenario: A later run updates its own comment and never a person's
    Given the pull request has comment 8 by a "User" and comment 9 by a "Bot", both with the marker
    When the GitHub Action runs with "ADRKEEP_COMMENT=true"
    Then the action sent "PATCH repos/o/r/issues/comments/9" listing "0042"

  @req:packaging-and-compat/github-action-keeps-one-decisions-comment
  Scenario: A refused comment leaves the audit result alone
    Given the token of the pull request is read-only
    When the GitHub Action runs with "ADRKEEP_COMMENT=true"
    Then the command exits with code 0
    And stderr contains "pull-requests: write"
