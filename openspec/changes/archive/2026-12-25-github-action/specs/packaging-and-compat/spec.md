## ADDED Requirements

### Requirement: GitHub Action audits pull requests

The root `action.yml` SHALL install adrkeep in a private environment and run `audit --format github`. On a pull request it MUST compare with the base branch (`--pre-merge --base`, and `--changed-only` unless turned off) and MUST exit `2` with a hint when the base branch is not in the checkout. Inputs MUST reach the script as environment variables, never as shell text.

#### Scenario: Pull request
- **WHEN** a workflow uses the action on a pull request into `main` with full history
- **THEN** it runs `adrkeep audit --format github --pre-merge --base origin/main --changed-only`

### Requirement: GitHub Action keeps one decisions comment

With `comment: true` on a pull request, the action SHALL keep exactly one comment listing the active and do-not-follow decisions for the changed files, updating its own earlier comment. Record text MUST be shown as literal text. It MUST NOT touch a person's comment, and a refused write MUST be a warning that leaves the audit result alone.

#### Scenario: Second push
- **WHEN** the pull request already has the action's comment and a new commit changes which decisions apply
- **THEN** that comment is updated and no second one is posted
