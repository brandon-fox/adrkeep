## Why

A decision that changes part of an older one has no way to say so: ADR-0009 amends ADR-0002 only in prose (#121). `relates_to` is parsed but no command writes it (#197). adr-tools and AdrMcp both have typed links.

## What Changes

- `amends` frontmatter list, shown in `graph`, the Mermaid index, and as `amended_by` in agent context, so an agent that reads the older decision is sent to the newer one too.
- `adrkeep link FROM amends|relates-to TO` writes one list on the FROM record. The reverse direction is derived, never stored, so the two sides cannot drift and the older record is not touched. This replaces the two-sided link both issues sketched.
- `ADR009` reports an `amends` link to a missing record as an error, and a `relates_to` one as a warning.
- `Amends` lines of adr-tools records are read the same way.

## Impact

- Affected specs: `lifecycle-graph`, `agent-context-mcp`. Additive command and schema fields, experimental tier.
