//! Canonical domain types, CLI JSON envelopes, and built-in catalogs.
//!
//! All types in this module serialize directly to the Draft 2020-12 JSON Schemas
//! stored under `schemas/` and validated by `crates/adrkeep-cli/tests/sdd_contracts.rs`.

use serde::{Deserialize, Serialize};

/// Lifecycle state of an Architecture Decision Record (`ADR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdrStatus {
    /// Draft decision open for review (`XXXX-<slug>.md` under `draft-xxxx`).
    Proposed,
    /// Active governing decision (`NNNN-<slug>.md`).
    Accepted,
    /// Terminal declined proposal (`NNNN-<slug>.md`).
    Rejected,
    /// Terminal retired decision no longer recommended for new code.
    Deprecated,
    /// Terminal replaced decision pointing to its successor via `superseded_by`.
    Superseded,
}

impl AdrStatus {
    /// Parses a case-insensitive status token from Markdown, CLI flags, or MCP params.
    ///
    /// Accepts `"approved"` as an alias for `Accepted` and tolerates the common
    /// historical misspelling `"superceded"` found in legacy ADR corpora.
    pub fn parse_token(raw: &str) -> Option<Self> {
        let token = raw
            .trim()
            .trim_end_matches(|c: char| !c.is_ascii_alphanumeric())
            .to_ascii_lowercase();
        match token.as_str() {
            "proposed" => Some(Self::Proposed),
            "accepted" | "approved" => Some(Self::Accepted),
            "rejected" => Some(Self::Rejected),
            "deprecated" => Some(Self::Deprecated),
            "superseded" | "superceded" => Some(Self::Superseded),
            _ => None,
        }
    }

    /// Returns the canonical lowercase status label used in YAML and MADR bullets.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Deprecated => "deprecated",
            Self::Superseded => "superseded",
        }
    }
}

/// On-disk Markdown metadata format detected for an ADR file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatVersion {
    /// Legacy `pyadr` / MADR 2.1.2 `* Status:` / `* Date:` bullet metadata.
    V1Madr2,
    /// Modern YAML frontmatter (`--- ... ---`) followed by Markdown headings.
    V2Frontmatter,
    /// Nygard records as `adr-tools` writes them (`## Status` section). Read, never written.
    Nygard,
}

/// Filename numbering scheme applied when creating new proposals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IdStrategy {
    /// Create drafts as `XXXX-<slug>.md` until promoted (prevents parallel PR collisions).
    #[default]
    DraftXxxx,
    /// Immediately assign the next sequential 4-digit ID (`NNNN-<slug>.md`).
    Sequential,
}

impl IdStrategy {
    /// Parses `"draft-xxxx"`, `"draft_xxxx"`, or `"sequential"` (case-insensitive).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "draft-xxxx" | "draft_xxxx" => Some(Self::DraftXxxx),
            "sequential" => Some(Self::Sequential),
            _ => None,
        }
    }
}

/// Highest-precedence source that configured `ResolvedConfig`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigSource {
    Cli,
    /// `ADR_*` environment variables.
    Env,
    /// Repository `.adr.toml`.
    Toml,
    /// Repository `pyproject.toml` `[tool.adr]`.
    Pyproject,
    /// Legacy `.adr` or `.git/config` INI section.
    LegacyIni,
    /// `adr-tools` `.adr-dir` file, or its `doc/adr` default.
    AdrDir,
    /// Built-in fallback defaults.
    Default,
}

/// Active CLI entrypoint persona detected from `ADRKEEP_INVOKED_AS` or `argv[0]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InvocationPersona {
    /// Primary `adrkeep` CLI surface.
    #[serde(rename = "adrkeep")]
    Adrkeep,
    /// Drop-in `pyadr` compatibility persona.
    #[serde(rename = "pyadr")]
    Pyadr,
    /// Drop-in `git-adr` workflow persona.
    #[serde(rename = "git-adr")]
    GitAdr,
}

impl InvocationPersona {
    /// Returns the canonical persona binary name (`"adrkeep"`, `"pyadr"`, or `"git-adr"`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Adrkeep => "adrkeep",
            Self::Pyadr => "pyadr",
            Self::GitAdr => "git-adr",
        }
    }

    /// Maps an executable stem or `ADRKEEP_INVOKED_AS` value (stripping `.exe`) to a persona.
    pub fn from_name(name: &str) -> Self {
        let lower = name.trim().to_ascii_lowercase();
        let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
        match stem {
            "pyadr" => Self::Pyadr,
            "git-adr" => Self::GitAdr,
            _ => Self::Adrkeep,
        }
    }
}

/// Normalized ADR metadata shared across Format v1 and Format v2 records.
///
/// Matches `schemas/adr-frontmatter.schema.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdrFrontmatter {
    pub status: AdrStatus,
    pub date: String,
    #[serde(default = "default_archetype_name")]
    pub archetype: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<String>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        alias = "decision-makers"
    )]
    pub deciders: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affects: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_after: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supersedes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relates_to: Vec<String>,
    /// IDs of decisions this one changes in part while they stay in force. The reverse,
    /// "amended by", is always derived, so the two sides cannot disagree.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub amends: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecation_reason: Option<String>,
    /// Names the project-level fact this record decides (only `template` is defined).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decides: Option<String>,
    /// Archetype name chosen by a record with `decides: template`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
}

fn default_archetype_name() -> String {
    "default".to_string()
}

/// Markdown heading section (`##`–`######`) extracted with 1-indexed line spans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdrSection {
    pub heading_level: u8,
    pub heading_text: String,
    pub line_start: usize,
    pub line_end: usize,
    pub body_markdown: String,
}

/// Directed relationship edge declared by an ADR record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkRelation {
    Supersedes,
    SupersededBy,
    RelatesTo,
    Amends,
}

/// Individual cross-ADR relationship entry with its source line number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdrLink {
    pub target_numeric_id: String,
    pub relation_type: LinkRelation,
    pub is_reciprocal: bool,
    pub line_number: usize,
}

/// Full parsed representation of an ADR file (`schemas/adr-record.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdrRecord {
    pub adr_uid: String,
    pub numeric_id: Option<String>,
    pub is_draft_xxxx: bool,
    pub slug: String,
    pub file_path: String,
    pub format_version: FormatVersion,
    pub title: String,
    pub frontmatter: AdrFrontmatter,
    pub sections: Vec<AdrSection>,
    pub links: Vec<AdrLink>,
    pub content_sha256: String,
}

/// Diagnostic and audit severity levels mapped to SARIF and GitHub annotations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditSeverity {
    Error,
    Warning,
    Info,
}

/// Actionable structured error/warning entry embedded in [`CliEnvelope`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub severity: AuditSeverity,
    pub file_path: Option<String>,
    pub line_start: Option<usize>,
    pub line_end: Option<usize>,
    pub message: String,
    pub remediation_hint: Option<String>,
}

/// Universal `--json` output envelope (`schemas/cli-envelope.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliEnvelope<T> {
    pub schema_version: String,
    pub ok: bool,
    pub command: String,
    pub exit_code: i32,
    pub data: Option<T>,
    pub diagnostics: Vec<Diagnostic>,
}

impl<T> CliEnvelope<T> {
    /// Builds a successful `schema_version = "1.0"` envelope with `exit_code = 0`.
    pub fn success(command: impl Into<String>, data: T) -> Self {
        Self {
            schema_version: "1.0".to_string(),
            ok: true,
            command: command.into(),
            exit_code: 0,
            data: Some(data),
            diagnostics: Vec::new(),
        }
    }

    /// Builds a failed `schema_version = "1.0"` envelope carrying actionable diagnostics.
    pub fn failure(
        command: impl Into<String>,
        exit_code: i32,
        diagnostics: Vec<Diagnostic>,
    ) -> Self {
        Self {
            schema_version: "1.0".to_string(),
            ok: false,
            command: command.into(),
            exit_code,
            data: None,
            diagnostics,
        }
    }
}

/// Summary of an active `accepted` ADR returned by M4 `adr context` (`schemas/context-bundle.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveDecision {
    pub id: String,
    pub title: String,
    pub status: String,
    pub archetype: String,
    pub path: String,
    pub matched_by: Vec<String>,
    pub owners: Vec<String>,
    pub review_after: Option<String>,
    pub decision_summary: String,
    pub key_consequences: Vec<String>,
    /// IDs this decision replaced (either side of the supersession link), so an agent sees
    /// the lineage next to the decision. Omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supersedes: Vec<String>,
    /// Accepted decisions that amend this one; read them together. Omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub amended_by: Vec<String>,
}

/// Negative guardrail warning against following a `rejected`, `deprecated`, or `superseded` ADR (`Invariant I6`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoNotFollowNotice {
    pub id: String,
    pub title: String,
    pub status: AdrStatus,
    pub superseded_by: Option<String>,
    pub path: String,
    pub notice: String,
}

/// Token-budgeted context bundle returned by `adr context` (`schemas/context-bundle.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextBundle {
    pub queried_paths: Vec<String>,
    pub diff_base: Option<String>,
    /// Commit the records were read from, when the query asked for a past state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of_commit: Option<String>,
    pub token_budget: usize,
    pub token_estimate: usize,
    pub truncated: bool,
    pub active_decisions: Vec<ActiveDecision>,
    pub do_not_follow: Vec<DoNotFollowNotice>,
}

/// Outcome report emitted by mutating lifecycle commands (`schemas/lifecycle-result.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifecycleReport {
    pub action: String,
    pub records_dir: String,
    pub affected_files: Vec<String>,
    pub removed_files: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_record: Option<AdrRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_record: Option<AdrRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
}

/// Execution mode controlling which audit rules and draft gates apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditMode {
    /// Standard full check: every rule except the `ADR006` draft blocker. `ADR013` needs a
    /// base ref, and `scan_code_refs = false` turns the `ADR011` citation scan off.
    Full,
    /// Pre-merge CI gate: the full check plus the `ADR006` draft blocker.
    PreMerge,
    /// Legacy `pyadr check-adr-repo` structural parity mode (permits `XXXX-` drafts).
    CompatPyadr,
}

/// Individual governance finding with exact 1-indexed source/ADR line locations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditFinding {
    pub rule_id: String,
    pub severity: AuditSeverity,
    pub file_path: String,
    pub adr_id: Option<String>,
    pub line_start: usize,
    pub line_end: usize,
    pub is_grandfathered: bool,
    pub message: String,
    pub remediation_hint: String,
}

/// Aggregated repository audit payload (`schemas/audit-report.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditReport {
    pub mode: AuditMode,
    pub records_dir: String,
    pub checked_records: usize,
    pub scanned_source_files: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub grandfathered_count: usize,
    /// Findings left out because their file did not change since the base ref; `None` unless the
    /// audit was limited to changed files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unchanged_count: Option<usize>,
    pub fixed_files: Vec<String>,
    /// Template named by the live `decides: template` record; `None` when there is none.
    pub template_decision: Option<String>,
    pub findings: Vec<AuditFinding>,
}

/// Summary metadata for a resolved template archetype (`adr templates list|show`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchetypeDescriptor {
    pub name: String,
    pub tier: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_ttl_days: Option<u32>,
    pub required_frontmatter_keys: Vec<String>,
    pub required_sections: Vec<String>,
    /// `true` when this archetype is the configured `default_archetype`.
    #[serde(default)]
    pub active: bool,
}

/// Milestone implementation status advertised by `adr capabilities --json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandStatus {
    Ready,
    Planned,
}

/// ADR-0008 support tier: what the semver contract covers.
///
/// This enum, with [`builtin_command_catalog`] and [`builtin_surface_tiers`], is the
/// single owner of the tier lists; `README.md` and `docs/index.md` are generated from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportTier {
    /// Covered by semver (ADR-0008, ADR-0019).
    Supported,
    /// Shipped but may change in any release.
    Experimental,
    /// Present in the code, not supported.
    Deferred,
}

impl SupportTier {
    /// All tiers in documentation order.
    pub const ALL: [Self; 3] = [Self::Supported, Self::Experimental, Self::Deferred];
}

/// Single subcommand descriptor in [`CapabilitiesReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandDescriptor {
    pub name: String,
    pub status: CommandStatus,
    pub tier: SupportTier,
    pub milestone: String,
    pub summary: String,
}

/// Audit rule metadata exposed in `adr capabilities` and SARIF `driver.rules`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleCatalogEntry {
    pub rule_id: String,
    pub name: String,
    pub default_severity: AuditSeverity,
    pub description: String,
}

/// Serializable snapshot of `ResolvedConfig` included in `capabilities` and `config` output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedConfigSummary {
    pub repo_root: String,
    pub records_dir: String,
    pub config_source: ConfigSource,
    pub id_strategy: IdStrategy,
    pub default_archetype: String,
    pub template_pack_dir: Option<String>,
    pub strict_after_id: Option<u32>,
    pub strict_after_date: Option<String>,
    pub max_proposed_age_days: u32,
    pub scan_code_refs: bool,
    pub base_branch: String,
}

/// Self-describing CLI discovery payload (`schemas/capabilities.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilitiesReport {
    pub binary_name: String,
    pub invoked_as: InvocationPersona,
    pub version: String,
    pub non_interactive: bool,
    pub supported_personas: Vec<InvocationPersona>,
    pub supported_formats: Vec<String>,
    pub commands: Vec<CommandDescriptor>,
    pub audit_rules: Vec<RuleCatalogEntry>,
    pub resolved_config: ResolvedConfigSummary,
}

const READY_COMMANDS: &[(&str, &str, &str)] = &[
    (
        "capabilities",
        "M0",
        "Emit self-describing CLI capabilities, rules, and resolved repository config",
    ),
    (
        "schema",
        "M0",
        "Serve embedded Draft 2020-12 JSON Schemas offline",
    ),
    (
        "config",
        "M0",
        "Inspect or mutate repository configuration and source tier",
    ),
    (
        "mcp",
        "M0",
        "Run zero-extra-dependency JSON-RPC 2.0 MCP server over stdio",
    ),
    (
        "inspect",
        "M1",
        "Parse and inspect a Format v1 or Format v2 ADR record by ID, path, or slug",
    ),
    (
        "list",
        "M1",
        "Discover and parse ADR records in the configured records directory",
    ),
    (
        "init",
        "M2",
        "Initialize ADR repository directory, templates, and initial index",
    ),
    (
        "propose",
        "M2",
        "Create a new ADR draft (XXXX-slug.md or sequential NNNN-slug.md)",
    ),
    (
        "accept",
        "M2",
        "Accept a proposed ADR and assign its sequential numeric ID",
    ),
    (
        "reject",
        "M2",
        "Reject a proposed ADR and assign its sequential numeric ID",
    ),
    (
        "deprecate",
        "M2",
        "Mark an accepted ADR as deprecated with date and reason",
    ),
    (
        "supersede",
        "M2",
        "Atomically supersede an accepted ADR with bidirectional DAG validation",
    ),
    (
        "link",
        "M2",
        "Record that a decision amends or relates to another",
    ),
    (
        "index",
        "M2",
        "Regenerate index.md across all statuses with optional Mermaid lineage",
    ),
    (
        "graph",
        "M6",
        "Emit the decision lineage graph as Mermaid or nodes and edges (experimental)",
    ),
    (
        "sync",
        "M2",
        "Synchronize ADR filenames with their # Title heading slug",
    ),
    (
        "migrate",
        "M2",
        "Convert legacy Format v1 MADR 2.1.2 ADRs to Format v2 YAML frontmatter",
    ),
    (
        "commit",
        "M2",
        "Stage and commit ADR changes with standardized git-adr messages",
    ),
    (
        "helper",
        "M2",
        "Run pyadr/git-adr utility helpers (title-slug, title-lowercase, sync-filename)",
    ),
    (
        "pre-merge-checks",
        "M2",
        "Run git-adr baseline pre-merge checks including ADR006 draft gate",
    ),
    (
        "templates",
        "M3",
        "List and inspect 3-tier sandboxed ADR archetypes and schemas",
    ),
    (
        "audit",
        "M3",
        "Run the built-in governance and schema audit rules (text/json/sarif/github)",
    ),
    (
        "context",
        "M4",
        "Return token-budgeted active ADRs and do_not_follow guardrails for paths/diff",
    ),
    (
        "release",
        "M5",
        "Evaluate read-only REL001-REL010 release readiness gates and Conventional Commit bump status (release-please owns the release)",
    ),
];

const PLANNED_COMMANDS: &[(&str, &str, &str)] = &[];

const AUDIT_RULES: &[(&str, &str, AuditSeverity, &str)] = &[
    (
        "ADR001",
        "Duplicate ID",
        AuditSeverity::Error,
        "Two or more numbered ADRs share the same 4-digit ID prefix.",
    ),
    (
        "ADR002",
        "Filename / Slug Drift",
        AuditSeverity::Error,
        "Filename prefix disagrees with status or slug mismatches # Title.",
    ),
    (
        "ADR003",
        "Missing Core Metadata",
        AuditSeverity::Error,
        "Record lacks parseable title, valid status, or ISO-8601 date.",
    ),
    (
        "ADR004",
        "Archetype Schema Violation",
        AuditSeverity::Error,
        "Frontmatter field, TTL bound, or Markdown heading violates archetype schema.yaml.",
    ),
    (
        "ADR005",
        "Unfilled Boilerplate",
        AuditSeverity::Error,
        "Record still contains template placeholders such as TBD, TODO, or YYYY-MM-DD.",
    ),
    (
        "ADR006",
        "Proposed ADR on Protected Branch",
        AuditSeverity::Error,
        "Blocks merging proposed or XXXX- draft ADRs under --pre-merge.",
    ),
    (
        "ADR007",
        "Stale Proposal",
        AuditSeverity::Warning,
        "Proposed ADR exceeds configured max_proposed_age_days.",
    ),
    (
        "ADR008",
        "Expired Decision or Waiver",
        AuditSeverity::Warning,
        "Accepted record has review_after earlier than current date.",
    ),
    (
        "ADR009",
        "Broken or Cyclic Supersession Link",
        AuditSeverity::Error,
        "Supersession link is missing, asymmetric, non-accepted, or cyclic, or a superseded record names no successor.",
    ),
    (
        "ADR010",
        "Dead affects Path Glob",
        AuditSeverity::Warning,
        "Glob pattern in frontmatter affects matches zero repository files.",
    ),
    (
        "ADR011",
        "Stale In-Code Reference",
        AuditSeverity::Warning,
        "Source comment citing ADR-NNNN points to rejected, deprecated, superseded, or missing ADR.",
    ),
    (
        "ADR012",
        "Stale Index",
        AuditSeverity::Warning,
        "Existing records_dir/index.md does not match what `adrkeep index` would write.",
    ),
    (
        "ADR013",
        "Accepted Record Edited",
        AuditSeverity::Error,
        "With --base, an accepted, superseded, or deprecated ADR changed outside lifecycle metadata.",
    ),
    (
        "ADR014",
        "Template Decision Drift",
        AuditSeverity::Error,
        "default_archetype differs from the live template decision, two are live, or the named template is unknown.",
    ),
    (
        "ADR015",
        "Empty Required Section",
        AuditSeverity::Error,
        "Accepted Format v2 record has a required section with no text outside comments and code fences.",
    ),
];

/// ADR-0008 tier of a command. Commands not named here are supported.
fn command_tier(name: &str) -> SupportTier {
    match name {
        "capabilities" | "schema" | "mcp" | "templates" | "context" | "release" | "graph"
        | "link" => SupportTier::Experimental,
        "migrate" => SupportTier::Deferred,
        _ => SupportTier::Supported,
    }
}

fn map_commands(rows: &[(&str, &str, &str)], status: CommandStatus) -> Vec<CommandDescriptor> {
    rows.iter()
        .map(|(name, milestone, summary)| CommandDescriptor {
            name: (*name).to_string(),
            status,
            tier: command_tier(name),
            milestone: (*milestone).to_string(),
            summary: (*summary).to_string(),
        })
        .collect()
}

/// Returns the catalog of all implemented (`Ready`) and upcoming (`Planned`) CLI subcommands.
pub fn builtin_command_catalog() -> Vec<CommandDescriptor> {
    let mut all = map_commands(READY_COMMANDS, CommandStatus::Ready);
    all.extend(map_commands(PLANNED_COMMANDS, CommandStatus::Planned));
    all
}

/// Non-command surfaces (flags, personas, archetypes, formats) and their ADR-0008 tier.
const SURFACE_TIERS: &[(&str, SupportTier)] = &[
    ("the `pyadr` and `git-adr` personas", SupportTier::Supported),
    (
        "the `default` and `legacy-madr2` archetypes",
        SupportTier::Supported,
    ),
    ("the `--json` envelope", SupportTier::Supported),
    ("the pre-commit hooks", SupportTier::Supported),
    (
        "the `madr-2`, `madr-3`, `madr-4` and `madr-4-minimal` archetypes",
        SupportTier::Experimental,
    ),
    (
        "reading Nygard (`adr-tools`) records",
        SupportTier::Experimental,
    ),
    ("`init --agents`", SupportTier::Experimental),
    ("`inspect --impact`", SupportTier::Experimental),
    ("SARIF output", SupportTier::Deferred),
    ("fleet aggregation", SupportTier::Deferred),
    (
        "the extra archetypes (`security-waiver`, `data-contract`, `vendor-eval`, `rfc-lite`)",
        SupportTier::Deferred,
    ),
    ("org template packs", SupportTier::Deferred),
];

/// Returns the ADR-0008 tier of each non-command surface, in documentation order.
pub fn builtin_surface_tiers() -> Vec<(&'static str, SupportTier)> {
    SURFACE_TIERS.to_vec()
}

/// Returns metadata for every built-in governance rule. This catalog is the only list of them;
/// docs and help text point here instead of quoting a range that goes stale.
pub fn builtin_rule_catalog() -> Vec<RuleCatalogEntry> {
    AUDIT_RULES
        .iter()
        .map(|(rule_id, name, severity, description)| RuleCatalogEntry {
            rule_id: (*rule_id).to_string(),
            name: (*name).to_string(),
            default_severity: *severity,
            description: (*description).to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_envelope_serializes_with_expected_schema_keys() {
        let env = CliEnvelope::success("capabilities", serde_json::json!({"ready": true}));
        let val = serde_json::to_value(&env).expect("envelope serializes");
        assert_eq!(val["schema_version"], "1.0");
        assert_eq!(val["ok"], true);
        assert_eq!(val["command"], "capabilities");
        assert_eq!(val["exit_code"], 0);
        assert!(val["diagnostics"].is_array());
    }

    #[test]
    fn invocation_persona_handles_windows_suffix_and_aliases() {
        assert_eq!(
            InvocationPersona::from_name("adrkeep"),
            InvocationPersona::Adrkeep
        );
        assert_eq!(
            InvocationPersona::from_name("adrkeep.exe"),
            InvocationPersona::Adrkeep
        );
        assert_eq!(
            InvocationPersona::from_name("pyadr.exe"),
            InvocationPersona::Pyadr
        );
        assert_eq!(
            InvocationPersona::from_name("git-adr"),
            InvocationPersona::GitAdr
        );
    }

    #[test]
    fn rule_catalog_contains_every_rule() {
        let rules = builtin_rule_catalog();
        assert_eq!(rules.len(), 15);
        assert_eq!(rules.first().expect("first rule").rule_id, "ADR001");
        assert_eq!(rules.last().expect("last rule").rule_id, "ADR015");
    }
}
