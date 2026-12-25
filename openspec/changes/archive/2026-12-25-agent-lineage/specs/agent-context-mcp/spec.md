## ADDED Requirements

### Requirement: Context as of a past date or ref

`adrkeep context --as-of <YYYY-MM-DD|ref>` and the `as_of` argument of `adr_context_for_paths` SHALL take the records from the last commit on or before that day, or from that ref, and report it as `as_of_commit`. Paths and source citations stay today's. A date before the first commit or an unknown ref MUST fail without a bundle, and a diff base MUST be refused with it.

#### Scenario: Decision that was replaced later
- **WHEN** `0002` superseded `0001` in a commit of 2026-06-01 and `adrkeep context --as-of 2026-01-31 --json` runs
- **THEN** `data.active_decisions` contains only `0001`

#### Scenario: Records directory that moved later
- **WHEN** the records moved from `docs/adr` to `decisions` after the requested date, and neither the command line nor the environment names a directory
- **THEN** the records come from the directory that commit's settings files name

### Requirement: Pre-edit hook names the governing decisions

`adrkeep context --hook` SHALL read a Claude Code `PreToolUse` event on stdin and answer with the decisions covering `tool_input.file_path` as `hookSpecificOutput.additionalContext`. It MUST exit `0` and MUST NOT allow or refuse the edit, and MUST print nothing when no decision matches, the file is outside the repository, or the event is unreadable. `--json`, which asks for the envelope, MUST be refused with it. The Claude Code plugin SHALL register it for file edits.

#### Scenario: Agent edits a governed file
- **WHEN** the event names a file covered by accepted `0042`
- **THEN** `additionalContext` contains `0042` and there is no `permissionDecision`

## MODIFIED Requirements

### Requirement: Built-in offline stdio MCP server

`adrkeep mcp` SHALL serve newline-delimited JSON-RPC 2.0 over stdio (`serverInfo.name = "adrkeep"`), supporting `initialize`, silent notifications, `ping`, 13 tools (`adr_capabilities`, `adr_get`, `adr_list`, `adr_list_templates`, `adr_propose`, `adr_accept`, `adr_reject`, `adr_deprecate`, `adr_supersede`, `adr_audit`, `adr_context_for_paths`, `adr_search`, `adr_graph`), 3 resources/templates, and 2 prompts.

#### Scenario: MCP server serves context, resources, and prompts over stdio
- **WHEN** a client streams `initialize`, `tools/call` for `adr_context_for_paths`, `resources/read`, and `prompts/get` to `adrkeep mcp`
- **THEN** `adrkeep mcp` responds in JSON-RPC 2.0 with valid tool payloads, `adr://` resources, and compliance prompts

#### Scenario: Lineage of one decision over MCP
- **WHEN** a client calls `adr_graph` with `id` `0002`, which supersedes `0001`
- **THEN** the payload holds both nodes and the edge from `0002` to `0001` with relation `supersedes`

### Requirement: Idempotent agent and MCP workspace bootstrap

`adrkeep init --mcp` MUST merge an `adrkeep` server (`adrkeep mcp`) into `.mcp.json` keeping other servers; `adrkeep init --agents` SHALL imply `--mcp`, write the `adr-guardrails`, `adr-propose`, `adr-lifecycle`, `adr-review` and `adr-lineage` skills under `.agents/skills/`, remove an unedited legacy `adr` skill, maintain the managed `AGENTS.md` block, import `AGENTS.md` from `GEMINI.md` and an existing `CLAUDE.md`, and merge it into `.gemini/settings.json`.

#### Scenario: Init --agents bootstraps skills, AGENTS.md, and .mcp.json idempotently
- **WHEN** `adrkeep init --format v2 --agents --json` runs twice in a repository
- **THEN** the five `.agents/skills/adr-*/SKILL.md` files, `AGENTS.md`, and `.mcp.json` exist with exactly one managed `adrkeep` block and preserved sibling entries

#### Scenario: Init --agents wires Gemini CLI and Claude Code
- **WHEN** `adrkeep init --agents --json` runs twice in a repository with an existing `.gemini/settings.json`
- **THEN** `GEMINI.md` imports `@./AGENTS.md` once, `.gemini/settings.json` keeps its servers and gains `adrkeep`, and the managed `AGENTS.md` block names the `.agents/skills/` skills for tools that do not load them

#### Scenario: Init --agents imports AGENTS.md into an existing CLAUDE.md
- **WHEN** `adrkeep init --agents --json` runs twice in a repository with a `CLAUDE.md` that does not import `AGENTS.md`
- **THEN** `CLAUDE.md` keeps its text and ends with `@AGENTS.md` exactly once; a repository without `CLAUDE.md` gets none
