---
status: proposed
date: 2026-12-13
archetype: default
owners:
  - "@brandon-fox"
affects:
  - "crates/adrkeep-core/src/lifecycle/index.rs"
  - "crates/adrkeep-core/src/context.rs"
review_after: 2027-03-31
---

# Emit decision lineage as data and leave rendering to existing tools

## Context

Brandon wants developers to trace decisions over time, see what a decision implies, and link a decision to the code it affects, with lineage visible in the decision log (#99). The data already exists: `supersedes`, `superseded_by` and `relates_to` links, `affects:` globs and `ADR-NNNN` citations. What is missing is a way to read it as one graph.

Renderers already exist where teams read ADRs: GitHub, MkDocs Material and Backstage all draw Mermaid. A built-in viewer would be a second product to maintain, against the YAGNI stance in ADR-0008.

Measured 2026-12-12: today's whole-repo graph is 15 KB / 62 edges at 100 decisions, 153 KB / 719 edges at 1,000 and 1.5 MB / 7,085 edges at 9,999. Mermaid refuses diagrams over `maxTextSize` (default 50,000 characters) and `maxEdges` (500 in older releases still embedded by many tools, 5,000 in current Mermaid). GitHub blocks Mermaid `click` links, so node links cannot be relied on.

## Decision

**adrkeep emits lineage as data and as plain Mermaid text; existing tools render it. No viewer.**

* `adrkeep graph --json` returns every record as a node (`id`, `title`, `status`, `date`, `path`) and every declared link as an edge (`from`, `to`, `relation`), validated by `schemas/graph.schema.json`. This shape is also the agent contract for the `adr-lineage` skill (#117). It is never truncated.
* `adrkeep graph [ID]` without `--json` prints Mermaid for the whole graph or one decision's neighbourhood.
* `index --mermaid` styles nodes by status, draws `supersedes` solid and `relates_to` dashed, and keeps file links in the list below the graph rather than as `click` lines. It stays under 500 edges and 50,000 characters by scoping: first to decisions that have a link, then to links from active decisions; past that it omits the graph and says how to get it.
* `inspect <ID> --impact` lists each `affects:` glob with the files it matches and each file citing the decision, and names the decision that now governs a superseded one.
* `context` reports what each active decision supersedes, so an agent sees the lineage next to the guardrail.
* The unused `amends` relation is removed. All of it ships in the experimental tier, with no new runtime dependency.

## Consequences

* Good: one source of truth (the records) feeds GitHub, MkDocs, Backstage and agents without adrkeep owning a UI.
* Good: large repositories keep a working index; the full graph stays available as data.
* Trade-off: no timeline. A record has one `date`, which `supersede` and `deprecate` overwrite by design; a timeline needs `git log --follow` or new dated fields. Revisit once the graph is used.
* Trade-off: impact for Format v1 records is limited to citations, because only Format v2 carries `affects:`.
* Kill criterion: if by 2027-03-31 (the v0.2.0 adoption date) no issue, discussion or downstream repository uses `graph`, `inspect --impact` or the index graph, remove all three together through a superseding ADR. Do not remove `graph --json` alone: past the index limits it is the only full graph, and agents read it.
