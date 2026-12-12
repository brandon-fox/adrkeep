---
status: proposed
date: 2026-12-12
archetype: default
review_after: 2027-03-31
owners:
  - "@brandon-fox"
affects:
  - "crates/adrkeep-core/src/audit/**"
  - "crates/adrkeep-cli/src/main.rs"
---

# Detect edits to accepted ADRs by diffing against the base branch

## Context

Issue #119: `audit --pre-merge --deny-warnings` passes when an accepted ADR's text is edited in place, when a record is hand-written as accepted without `propose`, when `superseded` has no successor, and when index.md is stale. The last two are pure file checks (ADR009 extension, ADR012). The first two need history: a single checkout cannot tell an edited accepted record from a new one, and squash merges erase how a record became accepted. Audit has so far been a pure function of the working tree.

## Decision

Add `audit --base <rev>` and rule ADR013 (error). With `--base`, audit compares every accepted or later record that exists at the merge-base of `<rev>` and HEAD (matched by numeric ID, not path, so `sync` renames are fine) with its working-tree copy. Any change to the body outside lifecycle metadata (status, date, superseded_by, deprecation reason, review_after) is ADR013, unless the record changed Format version (migrate). Without `--base` the rule does not run: no silent guessing of a base ref from the environment, and CI opts in with `--base origin/<target>` on a full-history checkout. An unresolvable `--base` is a config error (exit 2). A record hand-written as accepted is not detected: inside a PR it is indistinguishable from `propose` then `accept`, and after a squash merge the history is gone. ADR013 plus review covers it; a future `amends` relation (#121) will be the sanctioned way to change an accepted record without superseding it.

### Options considered

1. **`--base` opt-in, body diff against the merge-base (chosen).** Deterministic, uses git plumbing audit already relies on for `context --diff`. Needs a full-history checkout in CI.
2. **Infer the base from `base_branch` / `origin/HEAD` whenever `--pre-merge` runs.** No flag to wire, but on a shallow CI checkout the base is missing and the rule silently does nothing, which is the failure #119 is about.
3. **Content hash stored in frontmatter at `accept`.** Works without history, but every existing accepted ADR lacks the hash (grandfathering needed), and anyone editing the text can recompute it, so it only catches accidents.

### Behaviour

* Given accepted ADR 0003 on `main`, when a PR changes a sentence in its Decision section and CI runs `audit --pre-merge --base origin/main`, then audit exits 1 with ADR013 naming the file.
* Given the same PR runs `adrkeep supersede 0003 0004` instead, when audit runs with `--base`, then 0003's status, date and `superseded_by` changed only, and audit exits 0.
* Given no `--base`, when audit runs, then ADR013 never fires.

## Consequences

* Positive: in-place edits to accepted decisions fail CI once the workflow passes `--base`; legitimate `accept`, `supersede`, `deprecate`, `sync` and `migrate` stay clean.
* Negative: typo fixes in accepted ADRs now need a supersede (or the future `amends`, #121) or a reviewer override; the dogfood CI job needs `fetch-depth: 0` and the base ref to opt in.
* Not covered: a record hand-written as `accepted` in a PR. Documented as review-only.
* Kill criteria (maintainer judges, by `review_after`): drop ADR012 and the ADR009 superseded-without-successor check if no external team reports lifecycle drift by 2027-03-31 (#119); drop ADR013 if it blocks more legitimate edits than it catches in the first 20 PRs that touch accepted ADRs.
