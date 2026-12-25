# Agent-Native CLI & Built-In MCP Server

Coding agents are a first-class persona in `adrkeep` (`ADR-0003`). Every command supports machine-readable output, automatic non-interactive safeguards, and zero-network stdio MCP tooling.

!!! warning "Experimental"
    The `--json` envelope (section 1) and non-interactive mode (section 2) are part of the v0.1 contract. Everything else on this page (`capabilities`, `schema`, `context`, `init --agents` / `--mcp`, and `mcp`) is experimental: shipped, but outside semver and may change between releases ([ADR-0008](../adr/0008-scope-v0-1-to-the-pyadr-replacement-core.md)).

## 1. Universal `--json` Envelope

Passing `--json` wraps every response—including errors—in [`cli-envelope.schema.json`](https://github.com/brandon-fox/adrkeep/blob/main/schemas/cli-envelope.schema.json):

```json
{
  "schema_version": "1.0",
  "ok": true,
  "command": "capabilities",
  "exit_code": 0,
  "data": { "...": "..." },
  "diagnostics": []
}
```

When a command fails, `ok` is `false`, `exit_code` is non-zero (`1` or `2`), and `diagnostics` includes structured `code`, `severity`, `file_path`, `line_start`, `line_end`, and an actionable `remediation_hint` so agents can self-correct on the next step.

## 2. Automatic Non-Interactive Execution

Non-interactive mode activates automatically when **any** of these is true:

* `--non-interactive` is passed
* `stdin` is not a terminal
* `CI` is `1`, `true`, or `yes`
* `ADR_AGENT` is `1`, `true`, or `yes`

`adrkeep` never spawns `$EDITOR` or stalls waiting on interactive prompts.

## 3. Self-Discovery (`adrkeep capabilities` & `adrkeep schema`)

Agents should never guess flags, archetype fields, or JSON structures:

```bash
# Discover active commands, the audit rule catalog, and resolved config
adrkeep capabilities --json

# Print embedded Draft 2020-12 JSON Schemas offline
adrkeep schema cli-envelope
adrkeep schema adr-frontmatter
adrkeep schema adr-record
adrkeep schema lifecycle-result
adrkeep schema audit-report
adrkeep schema capabilities
adrkeep schema context-bundle
```

## 4. Non-Interactive Proposal Creation (`--from-json`)

Write a JSON draft file and propose without an interactive editor:

```json
{
  "title": "Use ChaCha20-Poly1305 for Token Encryption",
  "archetype": "default",
  "owners": ["@security-team"],
  "affects": ["crates/auth/**"],
  "context": "Need fast authenticated encryption without AES-NI hardware.",
  "decision": "Adopt ChaCha20-Poly1305 via pure-Rust primitives.",
  "consequences": "Consistent constant-time throughput across ARM and x86."
}
```

```bash
adrkeep propose --from-json draft.json --json
```

---

## 5. Scoped Context & Negative Guardrails (`adrkeep context`)

Instead of stuffing every file in `docs/adr/` into an agent's context window, query only the decisions affecting touched paths or a git diff:

```bash
# Scope by repository-relative paths
adrkeep context crates/auth/token.rs --token-budget 1200 --json

# Scope by branch diff + uncommitted/untracked working-tree changes
adrkeep context --diff origin/main --json

# Which decisions covered this file in January, or at a release?
adrkeep context crates/auth/token.rs --as-of 2026-01-31
adrkeep context crates/auth/token.rs --as-of v1.2.0
```

* **`active_decisions`:** Only `accepted` ADRs matching `affects:` globs or explicit `ADR-NNNN` source citations (plus active successors reached by walking `superseded_by`).
* **`do_not_follow` (Invariant `I6`):** Matched `superseded`, `rejected`, or `deprecated` ADRs are strictly quarantined out of `active_decisions` into `do_not_follow` with explicit guardrail notices.
* **Token budgeting:** Deterministic serialization-based token budget enforcement (`--token-budget`, minimum `100`, default `2000`) compacts fields and sets `"truncated": true` when trimmed.

---

## 6. Agent & MCP Workspace Bootstrap (`adrkeep init --agents`)

Bootstrap repository agent instructions idempotently with a single command:

```bash
# Writes the .agents/skills/adr-* skill pack, updates AGENTS.md and GEMINI.md safely,
# and merges the adrkeep MCP server into .mcp.json and .gemini/settings.json
adrkeep init --agents

# Or only merge `adrkeep` into `.mcp.json` while preserving other servers
adrkeep init --mcp
```

`init --agents` writes five task-shaped skills, each a short `SKILL.md` whose description tells the agent when to use it:

| Skill | Use it to |
| --- | --- |
| `adr-guardrails` | Read the decisions that govern the files you edit and obey `do_not_follow`. |
| `adr-propose` | Draft a new ADR with `propose --from-json` and leave it proposed. |
| `adr-lifecycle` | Accept, reject, deprecate or supersede an ADR, only on the user's ask. |
| `adr-review` | Run `audit --pre-merge` and fix each finding from its remediation hint. |
| `adr-lineage` | Explain why code is the way it is: walk the links between decisions, now or at an earlier date. |

The skills point at `adrkeep capabilities --json` and `--help` for flags instead of repeating them. `init --agents` owns these five files and rewrites them on every run, so keep team-specific guidance in a skill with its own name. A copy of the earlier single `adr` skill is removed only if it is unedited.

Each agent tool reads a different subset of these files, so `init --agents` writes one owner per fact and points the others at it:

| Tool | Instructions | Skills | MCP server |
| --- | --- | --- | --- |
| Tools that read `AGENTS.md`, `.agents/skills/` and `.mcp.json` | `AGENTS.md` | `.agents/skills/` | `.mcp.json` |
| Codex | `AGENTS.md` | `.agents/skills/` | not `.mcp.json`: run `codex mcp add adrkeep -- adrkeep mcp`, or add `[mcp_servers.adrkeep]` with `command = "adrkeep"` and `args = ["mcp"]` to a trusted project's `.codex/config.toml` |
| Claude Code | `AGENTS.md` (read natively when there is no `CLAUDE.md`; an existing `CLAUDE.md` gains `@AGENTS.md`) | not loaded from `.agents/`; the managed `AGENTS.md` block names each `SKILL.md` to read | `.mcp.json` |
| Gemini CLI | `GEMINI.md`, which imports `@./AGENTS.md` | `.agents/skills/` | `.gemini/settings.json` |

An existing `GEMINI.md` or `CLAUDE.md` gains the import once and is otherwise left alone, and one that is a symlink to `AGENTS.md` is not touched. An import inside a fenced code block does not count, because neither tool follows it. If your Claude Code instructions live in `.claude/CLAUDE.md` or `CLAUDE.local.md` instead, add the import there yourself (`@../AGENTS.md` from `.claude/`). A `.gemini/settings.json` with comments is never rewritten, since that would drop them: `init` reports the entry to add by hand and still writes `.mcp.json` first; `.gemini/settings.json` keeps its other keys and servers.

`AGENTS.md` updates replace only the bounded `<!-- adrkeep:agents:start -->` … `<!-- adrkeep:agents:end -->` block, leaving custom repository rules intact.

---

## 6a. Per-Machine Install: Claude Code Plugin & Gemini CLI Extension

To give every repository on a machine the same skills and MCP server without running `init --agents` in each, install the packaged integration. Both are experimental (ADR-0008) and only wire `adrkeep mcp`: install the `adrkeep` binary separately and keep it on `PATH`.

**Claude Code** (plugin from this repository's marketplace):

```text
/plugin marketplace add brandon-fox/adrkeep
/plugin install adrkeep@adrkeep
```

Skills appear as `adrkeep:adr-guardrails`, `adrkeep:adr-propose`, `adrkeep:adr-lifecycle`, `adrkeep:adr-review` and `adrkeep:adr-lineage`, and the MCP server as `plugin:adrkeep:adrkeep`. The plugin has no fixed version, so `claude plugin update adrkeep@adrkeep` picks up every commit.

The plugin also runs `adrkeep context --hook` before each file edit. When a recorded decision covers the file, Claude reads it together with the result of that edit; otherwise the hook says nothing. It never blocks an edit, and does nothing in a repository without ADRs or with an adrkeep that predates the flag.

**Gemini CLI** (extension from a local checkout; Gemini installs extensions only from a repository root or a local path, and this repository's root holds its contributor `GEMINI.md`):

```bash
git clone https://github.com/brandon-fox/adrkeep
gemini extensions install ./adrkeep/integrations/gemini-extension
```

`gemini extensions list` then shows the `adrkeep` MCP server and the five skills.

The packaged `SKILL.md` files are generated copies of `crates/adrkeep-core/skills/`; `cargo test` fails if they drift (`UPDATE_PACKAGES=1 cargo test -p adrkeep-cli --test packaged_integrations` regenerates them and removes any that the owner folder no longer has).

---

## 7. Built-In Stdio MCP Server (`adrkeep mcp`)

`adrkeep mcp` runs a newline-delimited JSON-RPC 2.0 Model Context Protocol server over `stdin`/`stdout` with zero HTTP/async dependencies (`crates/adrkeep-mcp`).

### Client Configuration (`.mcp.json`)

```json
{
  "mcpServers": {
    "adrkeep": {
      "command": "adrkeep",
      "args": ["mcp"]
    }
  }
}
```

Or target a specific repository root: `"args": ["--repo-root", "/path/to/repo", "mcp"]`.

### Exposed MCP Tools (13 Ready)

| Tool Name | Status | Purpose |
| :--- | :--- | :--- |
| `adr_capabilities` | **Ready** | Return active commands, the audit rule catalog, and resolved config |
| `adr_get` | **Ready** | Parse and return a single `AdrRecord` by ID, stem, slug, or path |
| `adr_list` | **Ready** | List parsed ADR records (optional `status` filter) |
| `adr_list_templates` | **Ready** | List resolved 3-tier archetypes and `schema.yaml` requirements |
| `adr_propose` | **Ready** | Create a new `proposed` ADR draft (`XXXX-slug.md` or sequential) |
| `adr_accept` | **Ready** | Promote a proposed ADR to `accepted` with a sequential ID |
| `adr_reject` | **Ready** | Promote a proposed ADR to `rejected` with a sequential ID |
| `adr_deprecate` | **Ready** | Deprecate an `accepted` ADR with optional reason |
| `adr_supersede` | **Ready** | Atomically supersede an ADR with DAG validation (`accept` flag optional) |
| `adr_audit` | **Ready** | Run the audit (`pre_merge`, `compat_pyadr`, `fix`) |
| `adr_context_for_paths` | **Ready** | Token-budgeted active ADRs and `do_not_follow` guardrails (`adrkeep context`) |
| `adr_graph` | **Ready** | Decisions and their links as data, for one decision's lineage or all (`adrkeep graph`) |
| `adr_search` | **Ready** | Offline ranked search across ADR IDs, titles, tags, `affects:` globs, and Markdown bodies |

### MCP Resources & URI Templates

* **Static Resource:** `adr://index` (`text/markdown`) — Generated index preview across all status buckets.
* **URI Template:** `adr://record/{id}` (`text/markdown`) — Raw Markdown record resolved by numeric ID, slug, or path.
* **URI Template:** `adr://schema/{archetype}` (`application/json`) — Resolved 3-tier `schema.yaml` contract.

### MCP Prompts

* **`check_architectural_compliance`** (`paths`, `diff_base` optional): Embeds active decisions and `do_not_follow` guardrails into a compliance review prompt.
* **`draft_adr_for_diff`** (`diff_base`, `title` optional): Collects changed paths and available archetypes to guide drafting via `adr_propose`.

### Sample JSON-RPC Session

```bash
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"adr_context_for_paths","arguments":{"paths":["crates/adrkeep-core/src/lib.rs"]}}}' \
  | adrkeep mcp
```

Note that `notifications/initialized` has no `id`, so `adrkeep mcp` correctly emits no response line per JSON-RPC 2.0. Domain errors inside `tools/call` return `isError: true` with text guidance rather than crashing the transport session.
