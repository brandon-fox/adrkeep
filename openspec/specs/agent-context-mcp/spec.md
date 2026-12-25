# Agent Context and MCP Specification

## Purpose

> **v0.1 tiers:** the universal CLI JSON envelope and non-interactive safety requirement is supported. Capability/schema discovery, scoped context, MCP and agent workspace bootstrap are experimental: shipped but outside the semver contract (`docs/adr/0008-scope-v0-1-to-the-pyadr-replacement-core.md`).

Defines `adrkeep`'s deterministic agent-native CLI contract, offline schema/capability discovery, token-budgeted scoped context with negative guardrails, full built-in stdio MCP server, and workspace agent bootstrapper.

## Requirements

### Requirement: Universal CLI JSON envelope and non-interactive safety

With `--json`, every CLI command MUST emit a single JSON document conforming to `schemas/cli-envelope.schema.json`, including clap usage failures (`CLI_USAGE_ERROR`, exit `2`); under `--non-interactive`, `!stdin.is_terminal()`, `CI=true`, or `ADR_AGENT=1`, the CLI SHALL never spawn `$EDITOR`.

#### Scenario: CLI usage failure emits valid error envelope
- **WHEN** `adrkeep --json nonexistent-subcmd` executes headlessly
- **THEN** stdout validates against `cli-envelope.schema.json` with `ok = false`, `exit_code = 2`, and `diagnostics[0].code = "CLI_USAGE_ERROR"`

### Requirement: Offline capability and schema discovery

`adrkeep capabilities --json` MUST emit `CapabilitiesReport` conforming to `schemas/capabilities.schema.json` (persona, config summary, commands with their ADR-0008 `tier`, and the catalog of every audit rule), and `adrkeep schema <kind>` SHALL serve every embedded Draft 2020-12 schemas (`urn:adrkeep:schema:v1:*`) offline.

#### Scenario: Capabilities and schema queries execute with zero network I/O
- **WHEN** `adrkeep capabilities --json` and `adrkeep schema audit --json` run offline
- **THEN** both exit `0` with every audit rule and the `AdrAuditReport` Draft 2020-12 schema

#### Scenario: Capabilities expose the tier of every command
- **WHEN** `adrkeep capabilities --json` runs
- **THEN** every entry in `data.commands` has a `tier`, `migrate` is `deferred` and `mcp` is `experimental`

### Requirement: Scoped context resolution and Invariant I6 guardrails

`adrkeep context [PATHS...] [--diff <base>] [--token-budget <N>] [--json]` SHALL match ADRs via `affects:` globs and `ADR-NNNN` citations (falling back repo-wide when unscoped), include only `accepted` ADRs in `active_decisions` (`I6`), and place matching `superseded`/`rejected`/`deprecated` records in `do_not_follow`.

#### Scenario: Scoped context surfaces accepted replacement and blocks obsolete records
- **WHEN** `adrkeep context src/api/handler.rs --token-budget 600 --json` runs with an accepted ADR and a rejected ADR affecting `src/api/**`
- **THEN** stdout validates against `context-bundle.schema.json` with only the accepted ADR in `active_decisions` and the rejected ADR in `do_not_follow`

### Requirement: Context fails closed on duplicate IDs
`adrkeep context` and the `adr_context_for_paths` MCP tool MUST fail with `ADR001` (exit `1`) and return no bundle when two or more records share a numeric ID, naming every colliding file, so an agent never receives a partial set of decisions or guardrails.

#### Scenario: Colliding IDs block the bundle
- **WHEN** `0001-alpha.md` and `0001-gamma.md` both exist and `adrkeep context --json` runs
- **THEN** it exits `1` with diagnostic `ADR001` naming both files and `ok` is `false`

### Requirement: Context reports decision lineage
Each entry of `active_decisions` SHALL carry `supersedes`, the IDs it replaced (from either side of the supersession link), omitted when empty and kept when the entry is compacted for the token budget, so an agent sees what an active decision made obsolete.

#### Scenario: Context shows what an active decision replaced
- **WHEN** accepted `0002` supersedes `0001` and `adrkeep context --json` runs
- **THEN** the `0002` entry of `data.active_decisions` has `supersedes` containing `0001`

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

### Requirement: Unknown tool arguments are rejected
`tools/call` MUST answer JSON-RPC `-32602` naming the argument when `arguments` holds a key the tool's input schema does not declare, honoring `additionalProperties: false`.

#### Scenario: Undeclared argument
- **WHEN** `adr_propose` is called with `{"title":"y","template":"../../etc/passwd"}`
- **THEN** the response is error `-32602` mentioning `template` and nothing is written

### Requirement: Packaged agent integrations

The repository SHALL ship a Claude Code marketplace (`.claude-plugin/marketplace.json`) listing the `adrkeep` plugin in `integrations/claude-plugin/` and a Gemini CLI extension in `integrations/gemini-extension/`; each MUST carry byte-identical copies of the `init --agents` skills and the `adrkeep` MCP server entry `{ "command": "adrkeep", "args": ["mcp"] }`, and no context file of this repository.

#### Scenario: Packaged skills cannot drift from their owner
- **WHEN** `cargo test` runs after one packaged `SKILL.md` was edited by hand
- **THEN** the packaged integrations contract test fails and names the drifted file

### Requirement: Context names amendments

An active decision in the context bundle SHALL list the accepted decisions that amend it in `amended_by`, in JSON and in text, and MUST NOT list drafts or retired ones.

#### Scenario: Amended decision
- **WHEN** accepted `0003` amends `0002` and `adrkeep context` returns `0002`
- **THEN** its `amended_by` is `["0003"]`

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
