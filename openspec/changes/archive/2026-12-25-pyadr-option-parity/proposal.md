## Why

adrkeep is meant to replace `pyadr` without touching scripts, but only a few scenarios checked that (#65). Running real pyadr 0.19.0 side by side showed twelve commands or options that fail with exit `2`: `helper slug|lowercase|commit-message|branch-title` (#196), `accept|reject --toc` and `-c`, `check-adr-repo --no-proposed`, `config --list|--unset`, `git-adr config KEY [VALUE]`, `init --force|--adr-only-repo`, and `git-adr commit <file>`. `git-adr` commit messages differed too.

## What Changes

- Every pyadr and git-adr command and option above works, with pyadr's output where scripts capture it.
- `git-adr` commit messages follow pyadr: `docs(adr): [accepted] 0002-use-valkey`. `git-adr init` commits what it wrote.
- Five recorded pyadr sessions replay in the feature tests. The replay names the intended differences; anything else that differs fails.
- `init --force` erases records, so it exists only for the `pyadr` and `git-adr` names and refuses the repository root.

## Impact

- Affected spec: `packaging-and-compat`. All additive for `adrkeep`; the shims change `config KEY` output (`KEY = value`) and git-adr commit subjects to match pyadr.
- pyadr is never installed in CI; `tests/bdd/pyadr_sessions.py` says how to record again.
