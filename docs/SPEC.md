# Technical Architecture Overview: `adrkeep`

**Status:** Baseline Architecture Overview (released on PyPI; scope per [ADR-0008](./adr/0008-scope-v0-1-to-the-pyadr-replacement-core.md))  
**Target Architecture:** Pure safe Rust static multi-call binary (`adrkeep` / `pyadr` / `git-adr`; bare `adr` dropped per [ADR-0004](./adr/0004-rename-to-adrkeep-and-drop-bare-adr-binary.md)) + zero-dependency `maturin` Python wheels (`py3-none-<platform>.whl`)  
**Companion Documents & Normative Contracts:**
* Living Capability Specifications (Normative Behavioral "What"): [openspec/specs/](https://github.com/brandon-fox/adrkeep/tree/main/openspec/specs/)
* Draft 2020-12 JSON Schemas (Normative Wire Contracts): [schemas/](https://github.com/brandon-fox/adrkeep/tree/main/schemas/)
* Architecture Decision Records (Normative Architectural "Why"): [docs/adr/index.md](./adr/index.md)
* Product charter and data model: [PRD.md](./PRD.md), [ERD.md](./ERD.md)

---

## 1. Fast & Portable Architecture (`Rust` + `maturin` Binary Wheels)

To eliminate Python 3.12+ lock-in, `GitPython` / `cleo` vulnerability churn, and interpreter startup latency across polyglot repositories, `adrkeep` compiles a single stripped `#![forbid(unsafe_code)]` Rust multi-call binary (`< 5 MB`) distributed natively and inside zero-dependency `maturin` Python wheels (`bindings = "bin"`, `dependencies = []`).

```mermaid
flowchart TD
    bin["Single Static Rust Binary (adrkeep / under 5 MB)"]
    argv0["argv[0] & Native Launcher Dispatch"]
    cli_adr["adrkeep CLI (Primary Agent + Human Surface)"]
    cli_pyadr["pyadr Compat Shim (Legacy CLI & INI)"]
    cli_git["git-adr Compat Shim (Git Workflow)"]
    mcp["adrkeep mcp (Stdio JSON-RPC 2.0 Server)"]

    argv0 --> bin
    bin --> cli_adr
    bin --> cli_pyadr
    bin --> cli_git
    bin --> mcp

    cli_adr --> core["adrkeep-core (Pure Safe Rust Domain Engine)"]
    cli_pyadr --> core
    cli_git --> core
    cli_git --> gitwrap["Hardened git CLI Wrapper (std::process::Command)"]
    mcp --> core

    core --> cfg["ResolvedConfig (.adr.toml / pyproject.toml / .adr / git)"]
    core --> parser["Dual Parser & Atomic Writer (Format v1 + v2)"]
    core --> tpl["3-Tier Sandboxed minijinja + schema.yaml Engine"]
    core --> audit["Audit Engine"]
    core --> ctx["Scoped Agent Context Resolver (globs + diff + I6 guardrails)"]

    audit --> out["Outputs (Text / CLI JSON Envelope / GitHub; SARIF deferred)"]
    ctx --> gitwrap
```

### 1.1 Workspace Structure

```text
adrkeep/
├── Cargo.toml                  # Workspace manifest + #![forbid(unsafe_code)] + release LTO/strip
├── pyproject.toml              # maturin bindings = "bin", requires-python = ">=3.10", dependencies = []
├── deny.toml                   # cargo-deny license, CVE advisory, and duplicate-crate policy
├── .pre-commit-hooks.yaml      # Pre-commit hook definitions
├── docs/                       # MkDocs Material site (this site) + dogfood ADRs
├── .agents/skills/             # Antigravity & multi-agent skills (adr + openspec-*)
├── openspec/
│   ├── config.yaml             # OpenSpec project context & artifact rules
│   ├── specs/<capability>/     # Normative living capability specs (ADR-0005)
│   └── changes/                # In-flight OpenSpec delta proposals & archived changes
├── schemas/                    # Normative Draft 2020-12 JSON Schemas (urn:adrkeep:schema:v1:*)
├── crates/
│   ├── adrkeep-core/           # Domain model, parser, templates, lifecycle, audit, context, bootstrap
│   ├── adrkeep-mcp/            # Stdio JSON-RPC 2.0 MCP server (12 tools, 3 resources, 2 prompts)
│   └── adrkeep-cli/            # Multi-call CLI binary (`adrkeep`) + native `pyadr`/`git-adr` launchers
└── tests/
    ├── features/               # Executable Gherkin BDD specs (run by tests/bdd)
    └── wheel_smoke.py          # Clean-venv Python wheel + zero-dep verification
```

### 1.2 Supply-Chain & Binary Security Posture

Every workspace crate enforces `#![forbid(unsafe_code)]` and bans C `-sys` crates (`libgit2-sys`, `openssl-sys`), executing `git` safely via `std::process::Command` with validated refs (`validate_git_ref`) and `--` delimiters. Companion binaries (`pyadr`, `git-adr`) invoke `adrkeep` via Unix `CommandExt::arg0` without leaking `ADRKEEP_INVOKED_AS` into child git hooks (Windows sets it on the spawned child), and file reads enforce canonical `records_dir` containment (`PATH_TRAVERSAL`). Core dependencies stay minimal (`clap`, `serde`, `serde_json`, `serde_yaml` (replacement tracked in #8), `toml`, `toml_edit`, `minijinja`, `pulldown-cmark`, `ignore`, `globset`, `jiff`, `sha2`, `tempfile`, `thiserror`) and gated by `cargo deny check`.

---

## 2. Normative OpenSpec Specifications & JSON Schemas

Detailed behavioral requirements live in OpenSpec living capability specifications (kept concise under `openspec/specs/` per [ADR-0005](./adr/0005-evaluate-sdd-spec-management-frameworks-and-adopt-openspec.md)), paired with machine-checked Draft 2020-12 wire schemas:

| Capability Area | Normative Living Spec | Wire & Contract Schemas |
| :--- | :--- | :--- |
| **Config, Dual Parser & Writer** | [dual-parser/spec.md](https://github.com/brandon-fox/adrkeep/blob/main/openspec/specs/dual-parser/spec.md) | [adr-frontmatter.schema.json](https://github.com/brandon-fox/adrkeep/blob/main/schemas/adr-frontmatter.schema.json), [adr-record.schema.json](https://github.com/brandon-fox/adrkeep/blob/main/schemas/adr-record.schema.json) |
| **Lifecycle & Supersession DAG** | [lifecycle-graph/spec.md](https://github.com/brandon-fox/adrkeep/blob/main/openspec/specs/lifecycle-graph/spec.md) | [lifecycle-result.schema.json](https://github.com/brandon-fox/adrkeep/blob/main/schemas/lifecycle-result.schema.json), [cli-envelope.schema.json](https://github.com/brandon-fox/adrkeep/blob/main/schemas/cli-envelope.schema.json) |
| **Templates & Audit Engine** | [templates-and-audit/spec.md](https://github.com/brandon-fox/adrkeep/blob/main/openspec/specs/templates-and-audit/spec.md) | [audit-report.schema.json](https://github.com/brandon-fox/adrkeep/blob/main/schemas/audit-report.schema.json), [cli-envelope.schema.json](https://github.com/brandon-fox/adrkeep/blob/main/schemas/cli-envelope.schema.json) |
| **Agent-Native CLI, Context & MCP** | [agent-context-mcp/spec.md](https://github.com/brandon-fox/adrkeep/blob/main/openspec/specs/agent-context-mcp/spec.md) | [capabilities.schema.json](https://github.com/brandon-fox/adrkeep/blob/main/schemas/capabilities.schema.json), [context-bundle.schema.json](https://github.com/brandon-fox/adrkeep/blob/main/schemas/context-bundle.schema.json) |
| **Multi-Call Shims & Packaging** | [packaging-and-compat/spec.md](https://github.com/brandon-fox/adrkeep/blob/main/openspec/specs/packaging-and-compat/spec.md) | [cli-envelope.schema.json](https://github.com/brandon-fox/adrkeep/blob/main/schemas/cli-envelope.schema.json) |

---

## 3. SDD -> BDD -> TDD Verification Pipeline

```mermaid
flowchart LR
    sdd["1. SDD: OpenSpec Delta + schemas/*.schema.json"] --> bdd["2. BDD: Gherkin .feature (pytest-bdd)"]
    bdd --> red["3. TDD Red: Failing Unit / Proptest / Contract Test"]
    red --> green["4. TDD Green: Safe Rust Implementation (crates/adrkeep-*)"]
    green --> archive["5. Gate & Archive: fmt + clippy + test + adrkeep audit + openspec archive"]
    archive --> sdd
```

1. **SDD (OpenSpec + JSON Schemas):** Behavioral deltas are proposed in `openspec/changes/`, validated via `openspec validate --all --strict`, and archived into `openspec/specs/<capability>/spec.md`. JSON outputs are verified in [`sdd_contracts.rs`](https://github.com/brandon-fox/adrkeep/blob/main/crates/adrkeep-cli/tests/sdd_contracts.rs).
2. **BDD (pytest-bdd, black box; ADR-0009):** User-visible CLI, compatibility, lifecycle, audit, context, and MCP behaviors live in `tests/features/*.feature`.
3. **TDD (`cargo test --workspace`):** In-memory unit tests, `proptest` property tests, and Python wheel smoke checks (`tests/wheel_smoke.py`).
