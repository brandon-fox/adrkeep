---
name: adr-propose
description: Use when asked to record, draft or write up an architecture decision (an ADR), or when a change introduces or reverses an architectural choice. Drafts the record with adrkeep and leaves it proposed for a human.
---

# Propose an ADR (`adrkeep`)

1. Read `adrkeep propose --help` for the current flags, and `adrkeep templates list --json` if a non-default template may fit.
2. Check for an existing decision first: `adrkeep context <paths...> --json` and `adrkeep list --json`. If an accepted ADR already covers the topic, ask the user whether the new decision replaces it or adds to it. Only when they confirm a replacement, say so in the context, and hand off to the `adr-lifecycle` skill after a human accepts.
3. Write the draft as JSON (title, context, decision, consequences, owners, `affects` globs for the paths it governs) and run `adrkeep propose --from-json <file> --json` (MCP: `adr_propose`). Never hand-number a record or pick its filename.
4. Write real text: the forces and constraints in context, one clear decision, honest positive and negative consequences. No `TBD`.
5. Until it is accepted, you may revise the draft's body and frontmatter by hand. Never hand-edit its `status` or filename.
6. Stop with the ADR proposed. Accepting it is the human's call: report the path and ask.
