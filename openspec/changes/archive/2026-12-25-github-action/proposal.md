## Why

adrkit, adr-kit and ADR Guard each ship a GitHub Action, and adrkit's comments the governing decisions on the pull request. adrkeep needs setup steps copied by hand (#199, #200).

## What Changes

- `action.yml` at the repository root installs the matching adrkeep release and audits: pull requests against their base branch, other events in full.
- `comment: true` keeps one pull request comment with the active and obsolete decisions for the changed files. Experimental, as `context` is.
- CI runs the action from the checkout with the wheel it just built.

## Impact

- Affected spec: `packaging-and-compat`. No change to the binary. release-please keeps the default version current.
