## Why

An agent can ask which decisions cover a file, but not how they came about (#117, #204) or what applied at an earlier date (#202), and it only learns either when it remembers to ask (#203). adrkit, adr-kit, AdrMcp and ADR Guard each have at least one of these.

## What Changes

- MCP tool `adr_graph`, the data of `adrkeep graph --json` for one decision or all.
- Fifth skill `adr-lineage`, which walks those links to answer "why is this code this way".
- `adrkeep context --as-of <date|ref>`. It reads the records from git, because the dates inside a record cannot answer the question: `supersede` overwrites the acceptance date.
- `adrkeep context --hook`, registered by the Claude Code plugin before file edits. It informs and never blocks: refusing an edit stays with `audit` in CI.

## Impact

- Affected specs: `agent-context-mcp`. Additive flags, schema field and tool, experimental tier.
