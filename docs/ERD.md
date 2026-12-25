# Data Model: `adrkeep`

The diagram below is generated from [`crates/adrkeep-core/src/models.rs`](https://github.com/brandon-fox/adrkeep/blob/main/crates/adrkeep-core/src/models.rs) by `crates/adrkeep-core/tests/erd.rs`, and `cargo test` fails if it drifts. Wire contracts are the JSON Schemas in [`schemas/`](https://github.com/brandon-fox/adrkeep/tree/main/schemas/) (included in section 3); behavior is specified in [`openspec/specs/`](https://github.com/brandon-fox/adrkeep/tree/main/openspec/specs/).

There is no database. Each command reads the configuration files, templates, ADR Markdown files and (for `ADR011` and `context`) source comments from the repository and builds these types in memory.

## 1. Types

Each box is a public struct; enum-typed fields show the enum name. Lines are fields whose type is another struct (`o{` many, `o|` optional).

<!-- BEGIN GENERATED: erd (crates/adrkeep-core/tests/erd.rs; regenerate with UPDATE_DOCS=1) -->
```mermaid
erDiagram
    AdrFrontmatter {
        AdrStatus status
        string date
        string archetype
        string[] owners
        string[] deciders
        string[] tags
        string[] affects
        string review_after "optional"
        string[] supersedes
        string superseded_by "optional"
        string[] relates_to
        string[] amends
        string deprecation_reason "optional"
        string decides "optional"
        string template "optional"
    }
    AdrSection {
        int heading_level
        string heading_text
        int line_start
        int line_end
        string body_markdown
    }
    AdrLink {
        string target_numeric_id
        LinkRelation relation_type
        bool is_reciprocal
        int line_number
    }
    AdrRecord {
        string adr_uid
        string numeric_id "optional"
        bool is_draft_xxxx
        string slug
        string file_path
        FormatVersion format_version
        string title
        string content_sha256
    }
    Diagnostic {
        string code
        AuditSeverity severity
        string file_path "optional"
        int line_start "optional"
        int line_end "optional"
        string message
        string remediation_hint "optional"
    }
    CliEnvelope {
        string schema_version
        bool ok
        string command
        int exit_code
        T data "optional"
    }
    ActiveDecision {
        string id
        string title
        string status
        string archetype
        string path
        string[] matched_by
        string[] owners
        string review_after "optional"
        string decision_summary
        string[] key_consequences
        string[] supersedes
        string[] amended_by
    }
    DoNotFollowNotice {
        string id
        string title
        AdrStatus status
        string superseded_by "optional"
        string path
        string notice
    }
    ContextBundle {
        string[] queried_paths
        string diff_base "optional"
        string as_of_commit "optional"
        int token_budget
        int token_estimate
        bool truncated
    }
    LifecycleReport {
        string action
        string records_dir
        string[] affected_files
        string[] removed_files
        string index_path "optional"
        string git_branch "optional"
        string git_commit "optional"
        string output "optional"
    }
    AuditFinding {
        string rule_id
        AuditSeverity severity
        string file_path
        string adr_id "optional"
        int line_start
        int line_end
        bool is_grandfathered
        string message
        string remediation_hint
    }
    AuditReport {
        AuditMode mode
        string records_dir
        int checked_records
        int scanned_source_files
        int error_count
        int warning_count
        int grandfathered_count
        int unchanged_count "optional"
        string[] fixed_files
        string template_decision "optional"
    }
    ArchetypeDescriptor {
        string name
        string tier
        string summary
        int max_ttl_days "optional"
        string[] required_frontmatter_keys
        string[] required_sections
        bool active
    }
    CommandDescriptor {
        string name
        CommandStatus status
        SupportTier tier
        string milestone
        string summary
    }
    RuleCatalogEntry {
        string rule_id
        string name
        AuditSeverity default_severity
        string description
    }
    ResolvedConfigSummary {
        string repo_root
        string records_dir
        ConfigSource config_source
        IdStrategy id_strategy
        string default_archetype
        string template_pack_dir "optional"
        int strict_after_id "optional"
        string strict_after_date "optional"
        int max_proposed_age_days
        bool scan_code_refs
        string base_branch
    }
    CapabilitiesReport {
        string binary_name
        InvocationPersona invoked_as
        string version
        bool non_interactive
        InvocationPersona[] supported_personas
        string[] supported_formats
    }
    AdrRecord ||--|| AdrFrontmatter : frontmatter
    AdrRecord ||--o{ AdrSection : sections
    AdrRecord ||--o{ AdrLink : links
    CliEnvelope ||--o{ Diagnostic : diagnostics
    ContextBundle ||--o{ ActiveDecision : active_decisions
    ContextBundle ||--o{ DoNotFollowNotice : do_not_follow
    LifecycleReport ||--o| AdrRecord : primary_record
    LifecycleReport ||--o| AdrRecord : secondary_record
    AuditReport ||--o{ AuditFinding : findings
    CapabilitiesReport ||--o{ CommandDescriptor : commands
    CapabilitiesReport ||--o{ RuleCatalogEntry : audit_rules
    CapabilitiesReport ||--|| ResolvedConfigSummary : resolved_config
```
<!-- END GENERATED: erd -->

## 2. Invariants (I1–I6)

| Invariant | Rule | Enforced by |
| :--- | :--- | :--- |
| **I1: Draft and numeric ID exclusivity** | `AdrRecord.is_draft_xxxx` implies `numeric_id` is `None` and `status` is `proposed`. After `accept` or `reject`, `numeric_id` is a 4-digit ID (`0000`–`9999`) unique in the records directory. | `lifecycle/` and `ADR001`/`ADR002` |
| **I2: Supersession DAG and reciprocity** | `supersedes` and `superseded_by` links form a DAG with no self-loops or cycles. A `superseded` record names its successor in `superseded_by`, and the successor lists it in `supersedes` (`AdrLink.is_reciprocal`). | `lifecycle::supersede_adr` and `ADR009` |
| **I3: Terminal states** | `rejected`, `deprecated` and `superseded` are terminal. Lifecycle commands refuse to move a record out of them; there is no override. | `lifecycle/` state machine |
| **I4: Format-preserving updates** | Updating a Format v1 (MADR 2.1.2) record writes MADR 2.1.2 bullets back without rewriting untouched sections. Conversion to Format v2 happens only through `migrate`, which is deferred (ADR-0008). | `parser/writer.rs` |
| **I5: Bounded review window** | If an archetype sets `max_ttl_days`, `review_after` is required and must fall within `date + max_ttl_days`. An `accepted` record past `review_after` raises `ADR008`. | `templates/` and `ADR004`/`ADR008` |
| **I6: Negative guardrails** | When `context` matches a path, through `affects` globs or `ADR-NNNN` code comments, to a `superseded`, `rejected` or `deprecated` record, that record is left out of `ContextBundle.active_decisions` and listed in `do_not_follow`. | `context.rs` |

## 3. JSON Schema Contracts (`schemas/`)

Under `adrkeep`'s Spec-Driven Development discipline, these Draft 2020-12 JSON Schemas are committed under `schemas/` before code implementation and validated automatically on every test run. The excerpts below are included from those files when the site is built, so they always match `schemas/` (on GitHub the include line shows instead; open the linked file).

### 3.1 [`schemas/adr-frontmatter.schema.json`](https://github.com/brandon-fox/adrkeep/blob/main/schemas/adr-frontmatter.schema.json)

```json
--8<-- "schemas/adr-frontmatter.schema.json"
```

### 3.2 [`schemas/cli-envelope.schema.json`](https://github.com/brandon-fox/adrkeep/blob/main/schemas/cli-envelope.schema.json)

Every `adrkeep <subcommand> --json` invocation returns an instance matching this envelope so coding agents parse outcomes and self-heal failures uniformly:

```json
--8<-- "schemas/cli-envelope.schema.json"
```

### 3.3 [`schemas/context-bundle.schema.json`](https://github.com/brandon-fox/adrkeep/blob/main/schemas/context-bundle.schema.json)

Defines the `data` payload returned by `adrkeep context --json` and the `adr_context_for_paths` MCP tool:

```json
--8<-- "schemas/context-bundle.schema.json"
```
