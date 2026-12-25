//! ADR lifecycle state machine (`init`, `propose`, `accept`, `reject`,
//! `deprecate`, `supersede`, `index`, `sync`, `migrate`).
//!
//! Enforces **Invariants I1–I4**:
//! - `I1`: `XXXX-<slug>.md` drafts hold `numeric_id = None` and promote atomically to unique 4-digit IDs.
//! - `I2`: `supersede` validates DAG acyclicity and reciprocity before touching disk.
//! - `I3`: `rejected`, `deprecated`, and `superseded` are terminal sink states.
//! - `I4`: Format v1 (`MADR 2.1.2`) updates patch bullet metadata in-place without reformatting.

pub mod baseline_audit;
pub mod dag;
pub mod index;
pub mod lock;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;

use crate::config::ResolvedConfig;
use crate::git::GitError;
use crate::models::{
    AdrRecord, AdrStatus, AuditSeverity, ConfigSource, Diagnostic, FormatVersion, IdStrategy,
    LifecycleReport,
};
use crate::parser::lines::parse_filename_identity;
use crate::parser::writer::{
    apply_patch, atomic_create_str_like, atomic_write_str, migrate_v1_to_v2, stage_temp_file,
    stage_temp_file_like, MutationPatch,
};
use crate::parser::{discover_adr_files, parse_adr_file, resolve_adr_target, ParseError};
use crate::templates::{render_archetype, resolve_archetype, TemplateError, TemplateRenderContext};

use dag::SupersessionGraph;
use index::{refresh_existing_index_if_present, write_index_file};

/// Errors produced by ADR lifecycle transitions and repository mutations.
#[derive(Debug, Error)]
pub enum LifecycleError {
    /// Underlying discovery, lookup, or ADR003 parse error.
    #[error(transparent)]
    Parse(#[from] ParseError),
    /// Archetype lookup, schema parsing, or `minijinja` rendering failure.
    #[error(transparent)]
    Template(#[from] TemplateError),
    /// Filesystem I/O failure during read, temp staging, persist, or unlink.
    #[error("I/O error on '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    /// `accept`/`reject` called without a target when zero proposed drafts exist.
    #[error("no proposed ADR draft found in records directory")]
    NoProposedAdr,
    /// `accept`/`reject` called without a target when multiple proposed drafts exist.
    #[error("multiple proposed ADRs found ({}); specify target explicitly", matches.join(", "))]
    AmbiguousProposedAdr { matches: Vec<String> },
    /// Disallowed lifecycle state transition (e.g. mutating a terminal ADR under Invariant I3).
    #[error(
        "cannot {attempted_action} ADR '{id_or_path}' because its status is '{current_status}'"
    )]
    InvalidStateTransition {
        id_or_path: String,
        current_status: String,
        attempted_action: String,
        hint: String,
    },
    /// Target proposal filename already exists on disk.
    #[error("ADR file already exists at '{path}'")]
    AlreadyExists { path: String },
    /// Supersession operation would create a self-loop or cycle (`ADR009` / Invariant I2).
    #[error("supersession DAG error: {message}")]
    DagViolation { message: String },
    /// Computed numeric ID collides with an existing file (`ADR001` / Invariant I1).
    #[error("duplicate ADR ID collision '{numeric_id}' at '{path}'")]
    DuplicateId { numeric_id: String, path: String },
    /// Two or more records share a numeric ID, so any answer keyed by ID would be partial
    /// (`ADR001`, Invariant I1). Each entry is one ID and every file that carries it.
    #[error(
        "duplicate ADR IDs make the record set ambiguous: {}",
        describe_collisions(collisions)
    )]
    AmbiguousRecordSet {
        collisions: Vec<(String, Vec<String>)>,
    },
    /// Underlying `git` CLI error during branch/stage/commit automation.
    #[error(transparent)]
    Git(#[from] GitError),
    /// Caller supplied invalid or incomplete arguments (exit code `2`).
    #[error("{message}")]
    InvalidInput { message: String, hint: String },
    /// Effective `records_dir` is not a directory, so an audit would check nothing (exit code `2`).
    #[error("records_dir '{path}' does not exist or is not a directory")]
    RecordsDirMissing { path: String },
}

/// Remediation for duplicate numeric IDs: there is no renumber command, so it is a manual fix.
pub const DUPLICATE_ID_HINT: &str = "Rename all but one file of each pair to an unused 4-digit ID by hand, \
update `supersedes` / `superseded_by` / `relates_to` references and `ADR-NNNN` citations in source comments \
that meant the renamed record, then rerun `adrkeep audit`.";

fn describe_collisions(collisions: &[(String, Vec<String>)]) -> String {
    collisions
        .iter()
        .map(|(id, paths)| format!("{id} ({})", paths.join(", ")))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Fails closed with [`LifecycleError::AmbiguousRecordSet`] when any numeric ID is carried by
/// more than one record, so ID-keyed answers (context, graph) are never silently partial.
pub fn ensure_unique_ids(records: &[AdrRecord]) -> Result<(), LifecycleError> {
    let mut by_id: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for rec in records {
        if let Some(ref id) = rec.numeric_id {
            by_id
                .entry(id.as_str())
                .or_default()
                .push(rec.file_path.clone());
        }
    }
    let collisions: Vec<(String, Vec<String>)> = by_id
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(id, mut paths)| {
            paths.sort();
            (id.to_string(), paths)
        })
        .collect();
    if collisions.is_empty() {
        Ok(())
    } else {
        Err(LifecycleError::AmbiguousRecordSet { collisions })
    }
}

fn simple_diag(code: &str, file_path: Option<String>, message: String, hint: &str) -> Diagnostic {
    Diagnostic {
        code: code.to_string(),
        severity: AuditSeverity::Error,
        file_path,
        line_start: None,
        line_end: None,
        message,
        remediation_hint: Some(hint.to_string()),
    }
}

impl LifecycleError {
    /// Maps lifecycle errors to CLI exit codes (`1` for rule/state violations, `2` for usage/I/O).
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Parse(p) => p.exit_code(),
            Self::InvalidStateTransition { .. }
            | Self::AlreadyExists { .. }
            | Self::DagViolation { .. }
            | Self::DuplicateId { .. }
            | Self::AmbiguousRecordSet { .. } => 1,
            Self::Io { .. }
            | Self::Template(_)
            | Self::NoProposedAdr
            | Self::AmbiguousProposedAdr { .. }
            | Self::Git(_)
            | Self::InvalidInput { .. }
            | Self::RecordsDirMissing { .. } => 2,
        }
    }

    /// Converts this error into an actionable [`Diagnostic`] for `--json` envelopes.
    pub fn to_diagnostic(&self) -> Diagnostic {
        match self {
            Self::Parse(p) => p.to_diagnostic(),
            Self::Template(_) => simple_diag(
                "TEMPLATE_ERROR",
                None,
                self.to_string(),
                "Check `adrkeep templates list --json` and verify archetype template.md.j2 / schema.yaml.",
            ),
            Self::Io { path, .. } => simple_diag(
                "IO_ERROR",
                Some(path.clone()),
                self.to_string(),
                "Verify path permissions and free disk space.",
            ),
            Self::NoProposedAdr => simple_diag(
                "NO_PROPOSED_ADR",
                None,
                self.to_string(),
                "Create a draft first with `adrkeep propose <title>` or specify an explicit ADR ID.",
            ),
            Self::AmbiguousProposedAdr { .. } => simple_diag(
                "AMBIGUOUS_PROPOSED_ADR",
                None,
                self.to_string(),
                "Pass the specific ADR ID, stem, or path to accept/reject.",
            ),
            Self::InvalidStateTransition { hint, .. } => {
                simple_diag("INVALID_STATE_TRANSITION", None, self.to_string(), hint)
            }
            Self::AlreadyExists { path } => simple_diag(
                "ADR_ALREADY_EXISTS",
                Some(path.clone()),
                self.to_string(),
                "Choose a distinct ADR title or edit the existing file.",
            ),
            Self::DagViolation { message } => simple_diag(
                "ADR009",
                None,
                message.clone(),
                "Ensure supersession edges form a strict DAG without self-loops or cycles.",
            ),
            Self::DuplicateId { path, .. } => simple_diag(
                "ADR001",
                Some(path.clone()),
                self.to_string(),
                "Resolve duplicate numeric IDs with distinct 4-digit prefixes.",
            ),
            Self::AmbiguousRecordSet { collisions } => simple_diag(
                "ADR001",
                collisions
                    .first()
                    .and_then(|(_, paths)| paths.first().cloned()),
                self.to_string(),
                DUPLICATE_ID_HINT,
            ),
            Self::Git(_) => simple_diag(
                "GIT_ERROR",
                None,
                self.to_string(),
                "Verify repository git state, branch name, and user.name/user.email config.",
            ),
            Self::InvalidInput { hint, .. } => {
                simple_diag("INVALID_INPUT", None, self.to_string(), hint)
            }
            Self::RecordsDirMissing { path } => simple_diag(
                "CONFIG_ERROR",
                Some(path.clone()),
                self.to_string(),
                "Fix `records_dir` in your adrkeep config, pass `--records-dir`, or run `adrkeep init`.",
            ),
        }
    }
}

/// Optional structured draft payload accepted by [`propose_adr`] (`--from-json` / MCP).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DraftInput {
    pub archetype: Option<String>,
    pub review_after: Option<String>,
    pub context: Option<String>,
    pub decision: Option<String>,
    pub consequences: Option<String>,
    pub options: Vec<String>,
    pub drivers: Vec<String>,
    pub owners: Vec<String>,
    pub deciders: Vec<String>,
    pub tags: Vec<String>,
    pub affects: Vec<String>,
    /// Archetype chosen by a `template-decision` record.
    pub template: Option<String>,
}

pub(crate) fn today_iso() -> String {
    crate::dates::today().to_string()
}

pub(crate) fn rel_path(repo_root: &Path, path: &Path) -> String {
    let canon_root = repo_root
        .canonicalize()
        .unwrap_or_else(|_| repo_root.to_path_buf());
    path.strip_prefix(repo_root)
        .or_else(|_| path.strip_prefix(&canon_root))
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Re-checks, right before a write, that `path`'s parent still resolves inside the repository,
/// so a `records_dir` swapped for an outside symlink after config validation is refused.
pub(crate) fn ensure_inside_repo(repo_root: &Path, path: &Path) -> Result<(), LifecycleError> {
    let parent = path.parent().unwrap_or(repo_root);
    let io = |source| LifecycleError::Io {
        path: parent.display().to_string(),
        source,
    };
    let canon_parent = parent.canonicalize().map_err(io)?;
    let canon_root = repo_root.canonicalize().map_err(io)?;
    if canon_parent.starts_with(&canon_root) {
        Ok(())
    } else {
        Err(LifecycleError::Parse(ParseError::PathTraversal {
            query: path.display().to_string(),
            records_dir: canon_root.display().to_string(),
        }))
    }
}

pub(crate) fn atomic_write_rel(
    repo_root: &Path,
    path: &Path,
    content: &str,
) -> Result<String, LifecycleError> {
    ensure_inside_repo(repo_root, path)?;
    atomic_write_str(path, content).map_err(|source| LifecycleError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(rel_path(repo_root, path))
}

/// Takes the ID-allocation lock when `records_dir` exists; a missing directory fails later
/// with the caller's own, clearer error.
fn lock_records(records_dir: &Path) -> Result<Option<lock::RecordsLock>, LifecycleError> {
    if records_dir.is_dir() {
        lock::RecordsLock::acquire(records_dir).map(Some)
    } else {
        Ok(None)
    }
}

/// Creates `path` (which must not exist) with `like`'s permissions, never overwriting a file
/// that appeared after the caller's existence check.
fn create_new_rel(
    repo_root: &Path,
    path: &Path,
    like: Option<&Path>,
    content: &str,
) -> Result<String, LifecycleError> {
    ensure_inside_repo(repo_root, path)?;
    atomic_create_str_like(path, like, content).map_err(|source| {
        if source.kind() == std::io::ErrorKind::AlreadyExists {
            LifecycleError::AlreadyExists {
                path: rel_path(repo_root, path),
            }
        } else {
            LifecycleError::Io {
                path: path.display().to_string(),
                source,
            }
        }
    })?;
    Ok(rel_path(repo_root, path))
}

/// Rejects control characters (including CR/LF, ESC and C1 codes) in a single-line field, so
/// a value can neither add Format v1 metadata bullets nor carry terminal escape sequences.
pub fn validate_single_line(field: &str, value: &str) -> Result<(), LifecycleError> {
    validate_text(field, value, false)
}

fn validate_text(field: &str, value: &str, multi_line: bool) -> Result<(), LifecycleError> {
    // In multi-line fields a CR is allowed only as part of a CRLF line ending; a lone CR
    // would let terminal output overwrite the start of a line.
    let mut chars = value.chars().peekable();
    let mut bad = None;
    while let Some(c) = chars.next() {
        let allowed =
            multi_line && (matches!(c, '\n' | '\t') || (c == '\r' && chars.peek() == Some(&'\n')));
        if c.is_control() && !allowed {
            bad = Some(c);
            break;
        }
    }
    match bad {
        None => Ok(()),
        Some(c) => Err(LifecycleError::InvalidInput {
            message: format!(
                "{field} contains control character U+{:04X}, which is not allowed",
                u32::from(c)
            ),
            hint: if multi_line {
                "Remove escape and other control characters; newlines and tabs are fine here."
                    .to_string()
            } else {
                "Use a single line of plain text without newlines or escape characters.".to_string()
            },
        }),
    }
}

fn validate_draft_input(draft: &DraftInput) -> Result<(), LifecycleError> {
    for (field, value) in [
        ("archetype", draft.archetype.as_deref()),
        ("review_after", draft.review_after.as_deref()),
    ] {
        if let Some(v) = value {
            validate_text(field, v, false)?;
        }
    }
    for (field, value) in [
        ("context", draft.context.as_deref()),
        ("decision", draft.decision.as_deref()),
        ("consequences", draft.consequences.as_deref()),
    ] {
        if let Some(v) = value {
            validate_text(field, v, true)?;
        }
    }
    for (field, items) in [
        ("owners", &draft.owners),
        ("deciders", &draft.deciders),
        ("tags", &draft.tags),
        ("affects", &draft.affects),
    ] {
        for item in items {
            validate_text(field, item, false)?;
        }
    }
    Ok(())
}

fn read_str(path: &Path) -> Result<String, LifecycleError> {
    fs::read_to_string(path).map_err(|source| LifecycleError::Io {
        path: path.display().to_string(),
        source,
    })
}

fn scan_all_records(
    repo_root: &Path,
    records_dir: &Path,
) -> Result<Vec<AdrRecord>, LifecycleError> {
    let paths = discover_adr_files(records_dir).map_err(|source| LifecycleError::Io {
        path: records_dir.display().to_string(),
        source,
    })?;
    let mut records = Vec::with_capacity(paths.len());
    for path in paths {
        records.push(parse_adr_file(repo_root, &path)?);
    }
    Ok(records)
}

fn next_numeric_id(records_dir: &Path) -> Result<u32, LifecycleError> {
    let paths = discover_adr_files(records_dir).map_err(|source| LifecycleError::Io {
        path: records_dir.display().to_string(),
        source,
    })?;
    let mut max_id: Option<u32> = None;
    for path in paths {
        let (num_opt, _, _) = parse_filename_identity(&path);
        if let Some(id_str) = num_opt {
            if let Ok(parsed) = id_str.parse::<u32>() {
                max_id = Some(max_id.map_or(parsed, |cur| cur.max(parsed)));
            }
        }
    }
    let next = max_id.map_or(1, |m| m + 1);
    if next > 9999 {
        return Err(LifecycleError::InvalidInput {
            message: "ADR numeric ID limit (9999) exceeded.".to_string(),
            hint: "Archive or consolidate older ADRs before creating ID > 9999.".to_string(),
        });
    }
    Ok(next)
}

fn non_empty_slug(rec: &AdrRecord) -> String {
    if rec.slug.is_empty() {
        crate::slug::filename_slug(&rec.title)
    } else {
        rec.slug.clone()
    }
}

fn render_adr_via_template(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    archetype_name: &str,
    title: &str,
    status: AdrStatus,
    date: &str,
    draft: &DraftInput,
) -> Result<String, LifecycleError> {
    let resolved = resolve_archetype(repo_root, cfg, archetype_name)?;
    let ctx = TemplateRenderContext {
        title: title.to_string(),
        status: status.as_str().to_string(),
        date: date.to_string(),
        archetype: resolved.name.clone(),
        owners: draft.owners.clone(),
        deciders: draft.deciders.clone(),
        tags: draft.tags.clone(),
        affects: draft.affects.clone(),
        review_after: draft.review_after.clone(),
        context: draft.context.clone().unwrap_or_else(|| {
            "Describe the architectural forces and problem context.".to_string()
        }),
        decision: draft.decision.clone().unwrap_or_else(|| {
            "Describe the chosen architectural decision and rationale.".to_string()
        }),
        consequences: draft.consequences.clone().unwrap_or_else(|| {
            "List positive, negative, and operational consequences.".to_string()
        }),
        options: if draft.options.is_empty() {
            vec![title.to_string()]
        } else {
            draft.options.clone()
        },
        drivers: draft.drivers.clone(),
        template: draft.template.clone(),
    };
    Ok(render_archetype(&resolved, &ctx)?)
}

fn legacy_template_v1() -> &'static str {
    "# [short title of solved problem and solution]\n\n* Status: proposed\n* Deciders: [list everyone involved in the decision]\n* Date: YYYY-MM-DD\n\n## Context and Problem Statement\n\n[Describe the context and problem statement.]\n\n## Decision Outcome\n\nChosen option: \"[option 1]\", because [justification].\n"
}

/// Writes accepted `0001` naming the chosen template, only when the log holds nothing but `0000`.
fn write_axiom_template_record(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    records_dir: &Path,
    affected: &mut Vec<String>,
) -> Result<bool, LifecycleError> {
    let records = scan_all_records(repo_root, records_dir)?;
    if records.iter().any(is_live_template_decision) {
        return Ok(true);
    }
    let only_axiom = records
        .iter()
        .all(|r| r.numeric_id.as_deref() == Some("0000"));
    if !only_axiom {
        return Ok(false);
    }
    let name = cfg.default_archetype.as_str();
    let title = format!("Use {name} as the ADR template");
    let path = records_dir.join(format!("0001-{}.md", crate::slug::filename_slug(&title)));
    if path.exists() {
        return Ok(true);
    }
    let draft = template_decision_draft(
        repo_root,
        cfg,
        &DraftInput {
            template: Some(name.to_string()),
            ..Default::default()
        },
    )?;
    let body = render_adr_via_template(
        repo_root,
        cfg,
        TEMPLATE_DECISION,
        &title,
        AdrStatus::Accepted,
        &today_iso(),
        &draft,
    )?;
    affected.push(atomic_write_rel(repo_root, &path, &body)?);
    Ok(true)
}

const TEMPLATE_DECISION: &str = "template-decision";

/// Checks that `template` names a usable Format v2 archetype and returns the trimmed name.
fn check_template_choice<'a>(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    template: Option<&'a str>,
) -> Result<&'a str, LifecycleError> {
    let name = template
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| LifecycleError::InvalidInput {
            message: "A template-decision record needs the template it chooses.".to_string(),
            hint: "Pass `--template <name>` (see `adrkeep templates list`).".to_string(),
        })?;
    let resolved = resolve_archetype(repo_root, cfg, name)?;
    if resolved.format != FormatVersion::V2Frontmatter || name == TEMPLATE_DECISION {
        return Err(LifecycleError::InvalidInput {
            message: format!("Template '{name}' cannot be the repository ADR template."),
            hint: "Choose a Format v2 archetype from `adrkeep templates list`.".to_string(),
        });
    }
    Ok(name)
}

/// Validates `--template` for a `template-decision` draft and fills prose that names the choice.
fn template_decision_draft(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    draft: &DraftInput,
) -> Result<DraftInput, LifecycleError> {
    let name = check_template_choice(repo_root, cfg, draft.template.as_deref())?;
    let mut out = draft.clone();
    out.template = Some(name.to_string());
    out.context.get_or_insert_with(|| {
        format!(
            "Every ADR in this repository follows one template, and this record names it ({name})."
        )
    });
    out.decision
        .get_or_insert_with(|| format!("Use the `{name}` template for new ADRs."));
    out.consequences.get_or_insert_with(|| {
        "New ADRs are validated against this template. Earlier records keep the template they were written under."
            .to_string()
    });
    Ok(out)
}

/// Initializes `<records_dir>`, `0000-record-architecture-decisions.md` (if absent),
/// `index.md`, and either `.adr.toml` (Format v2) or `template.md` (Format v1).
pub fn init_repo(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    format: FormatVersion,
    create_toml: bool,
) -> Result<LifecycleReport, LifecycleError> {
    let records_dir = repo_root.join(&cfg.records_dir);
    fs::create_dir_all(&records_dir).map_err(|source| LifecycleError::Io {
        path: records_dir.display().to_string(),
        source,
    })?;

    let mut affected = Vec::new();
    if create_toml
        && format == FormatVersion::V2Frontmatter
        && !repo_root.join(".adr.toml").exists()
        && !repo_root.join(".adr").exists()
    {
        let mut doc = toml_edit::DocumentMut::new();
        doc["records_dir"] = toml_edit::value(cfg.records_dir.as_str());
        doc["default_archetype"] = toml_edit::value(cfg.default_archetype.as_str());
        doc["id_strategy"] = toml_edit::value("draft-xxxx");
        let toml_body = doc.to_string();
        affected.push(atomic_write_rel(
            repo_root,
            &repo_root.join(".adr.toml"),
            &toml_body,
        )?);
    }

    if format == FormatVersion::V1Madr2 {
        let tpl_path = records_dir.join("template.md");
        if !tpl_path.exists() {
            affected.push(atomic_write_rel(
                repo_root,
                &tpl_path,
                legacy_template_v1(),
            )?);
        }
    }

    let existing = scan_all_records(repo_root, &records_dir)?;
    let has_0000 = existing
        .iter()
        .any(|r| r.numeric_id.as_deref() == Some("0000"));
    let mut primary_record = None;
    if !has_0000 {
        let adr0000_path = records_dir.join("0000-record-architecture-decisions.md");
        let draft = DraftInput {
            context: Some(
                "We want to record significant architectural decisions in version-controlled Markdown files."
                    .to_string(),
            ),
            decision: Some(
                "Adopt Lightweight Architecture Decision Records managed with adrkeep.".to_string(),
            ),
            consequences: Some(
                "Architectural history remains searchable, auditable, and scoped for humans and agents."
                    .to_string(),
            ),
            ..Default::default()
        };
        let archetype_name = if format == FormatVersion::V1Madr2 {
            "legacy-madr2"
        } else {
            cfg.default_archetype.as_str()
        };
        let body = render_adr_via_template(
            repo_root,
            cfg,
            archetype_name,
            "Record Architecture Decisions",
            AdrStatus::Accepted,
            &today_iso(),
            &draft,
        )?;
        affected.push(atomic_write_rel(repo_root, &adr0000_path, &body)?);
        primary_record = Some(parse_adr_file(repo_root, &adr0000_path)?);
    }

    let mut hint = None;
    if format == FormatVersion::V2Frontmatter
        && !write_axiom_template_record(repo_root, cfg, &records_dir, &mut affected)?
    {
        hint = Some(
            "note: this log has no template ADR. Record one with `adrkeep propose --type template-decision --template <name>`, then `adrkeep accept`."
                .to_string(),
        );
    }

    let index_rel = write_index_file(repo_root, &records_dir, false)?;
    affected.push(index_rel.clone());

    Ok(LifecycleReport {
        action: "init".to_string(),
        records_dir: cfg.records_dir.clone(),
        affected_files: affected,
        removed_files: Vec::new(),
        output: hint.map(|h| match primary_record.as_ref() {
            Some(rec) => format!("init: 0000 (accepted) -> {}\n{h}", rec.file_path),
            None => format!("init: log already has records\n{h}"),
        }),
        primary_record,
        secondary_record: None,
        index_path: Some(index_rel),
        git_branch: None,
        git_commit: None,
    })
}

// Infers Format v1 when existing records are all MADR 2.1.2, `template.md` exists,
// or config originated from a legacy `.adr` / `.git/config` INI file.
fn infer_repo_format(
    repo_root: &Path,
    records_dir: &Path,
    cfg: &ResolvedConfig,
    explicit: Option<FormatVersion>,
) -> FormatVersion {
    if let Some(fmt) = explicit {
        return fmt;
    }
    if let Ok(records) = scan_all_records(repo_root, records_dir) {
        if !records.is_empty() {
            if records
                .iter()
                .all(|r| r.format_version == FormatVersion::V1Madr2)
            {
                return FormatVersion::V1Madr2;
            }
            return FormatVersion::V2Frontmatter;
        }
    }
    if records_dir.join("template.md").is_file() || cfg.config_source == ConfigSource::LegacyIni {
        return FormatVersion::V1Madr2;
    }
    FormatVersion::V2Frontmatter
}

/// Checks a proposal's title and draft text, returning the trimmed title and its filename slug.
///
/// Callers that act before writing (such as cutting a branch) run this first so a rejected
/// proposal changes nothing.
pub fn validate_proposal<'a>(
    title: &'a str,
    draft: &DraftInput,
) -> Result<(&'a str, String), LifecycleError> {
    let trimmed_title = title.trim();
    validate_single_line("title", trimmed_title)?;
    validate_draft_input(draft)?;
    let slug = crate::slug::filename_slug(trimmed_title);
    if slug.is_empty() {
        return Err(LifecycleError::InvalidInput {
            message: format!("Title '{title}' yields an empty ASCII slug."),
            hint: "Provide a descriptive ADR title containing alphanumeric words.".to_string(),
        });
    }
    Ok((trimmed_title, slug))
}

/// Renders and creates a new `proposed` ADR (`XXXX-<slug>.md` or sequential `NNNN-<slug>.md`).
///
/// Refreshes `index.md` automatically if one already exists in `<records_dir>`.
pub fn propose_adr(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    title: &str,
    draft: &DraftInput,
    format_override: Option<FormatVersion>,
) -> Result<LifecycleReport, LifecycleError> {
    let (trimmed_title, slug) = validate_proposal(title, draft)?;

    let records_dir = repo_root.join(&cfg.records_dir);
    fs::create_dir_all(&records_dir).map_err(|source| LifecycleError::Io {
        path: records_dir.display().to_string(),
        source,
    })?;

    let _lock = lock_records(&records_dir)?;

    let format = infer_repo_format(repo_root, &records_dir, cfg, format_override);
    let archetype_name = match draft
        .archetype
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(explicit) => explicit,
        None if format == FormatVersion::V1Madr2 => "legacy-madr2",
        None => cfg.default_archetype.as_str(),
    };

    let template_draft;
    let draft = if archetype_name == TEMPLATE_DECISION {
        template_draft = template_decision_draft(repo_root, cfg, draft)?;
        &template_draft
    } else {
        draft
    };

    let filename = match cfg.id_strategy {
        IdStrategy::DraftXxxx => format!("XXXX-{slug}.md"),
        IdStrategy::Sequential => {
            let next = next_numeric_id(&records_dir)?;
            format!("{next:04}-{slug}.md")
        }
    };
    let target = records_dir.join(&filename);
    if target.exists() {
        return Err(LifecycleError::AlreadyExists {
            path: rel_path(repo_root, &target),
        });
    }

    let content = render_adr_via_template(
        repo_root,
        cfg,
        archetype_name,
        trimmed_title,
        AdrStatus::Proposed,
        &today_iso(),
        draft,
    )?;
    let mut affected = vec![create_new_rel(repo_root, &target, None, &content)?];
    let primary = parse_adr_file(repo_root, &target)?;

    let index_path = refresh_existing_index_if_present(repo_root, &records_dir)?;
    if let Some(ref idx) = index_path {
        affected.push(idx.clone());
    }

    Ok(LifecycleReport {
        action: "propose".to_string(),
        records_dir: cfg.records_dir.clone(),
        affected_files: affected,
        removed_files: Vec::new(),
        primary_record: Some(primary),
        secondary_record: None,
        index_path,
        git_branch: None,
        git_commit: None,
        output: None,
    })
}

fn resolve_sole_proposed_path(
    repo_root: &Path,
    records_dir: &Path,
) -> Result<PathBuf, LifecycleError> {
    resolve_sole_path(repo_root, records_dir, |rec| {
        rec.is_draft_xxxx || rec.frontmatter.status == AdrStatus::Proposed
    })
}

/// `XXXX` (any case) names the lone `XXXX-*` draft, the way pyadr users accept it (#53).
fn is_draft_placeholder(target: &str) -> bool {
    target.eq_ignore_ascii_case("XXXX")
}

fn resolve_sole_path(
    repo_root: &Path,
    records_dir: &Path,
    matches: impl Fn(&AdrRecord) -> bool,
) -> Result<PathBuf, LifecycleError> {
    let paths = discover_adr_files(records_dir).map_err(|source| LifecycleError::Io {
        path: records_dir.display().to_string(),
        source,
    })?;
    let mut proposed = Vec::new();
    for path in paths {
        let rec = parse_adr_file(repo_root, &path)?;
        if matches(&rec) {
            proposed.push(path);
        }
    }
    match proposed.len() {
        0 => Err(LifecycleError::NoProposedAdr),
        1 => Ok(proposed.remove(0)),
        _ => Err(LifecycleError::AmbiguousProposedAdr {
            matches: proposed.iter().map(|p| rel_path(repo_root, p)).collect(),
        }),
    }
}

/// Promotes a `proposed` ADR to `accepted` or `rejected` and assigns a 4-digit numeric ID.
///
/// If `target` is `None`, automatically selects the sole `proposed` / `XXXX-` record
/// (`pyadr` parity) or returns [`LifecycleError::NoProposedAdr`] / [`LifecycleError::AmbiguousProposedAdr`].
pub fn transition_proposed(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    target: Option<&str>,
    new_status: AdrStatus,
) -> Result<LifecycleReport, LifecycleError> {
    if !matches!(new_status, AdrStatus::Accepted | AdrStatus::Rejected) {
        return Err(LifecycleError::InvalidInput {
            message: format!("Unsupported promotion status '{}'.", new_status.as_str()),
            hint: "Use accept (accepted) or reject (rejected).".to_string(),
        });
    }

    let records_dir = repo_root.join(&cfg.records_dir);
    let _lock = lock_records(&records_dir)?;
    let src_path = match target {
        Some(q) if is_draft_placeholder(q) => {
            resolve_sole_path(repo_root, &records_dir, |rec| rec.is_draft_xxxx)?
        }
        Some(q) => resolve_adr_target(repo_root, &records_dir, q)?,
        None => match resolve_sole_proposed_path(repo_root, &records_dir) {
            Err(LifecycleError::NoProposedAdr) if new_status == AdrStatus::Accepted => {
                // No draft left: an interrupted template switch may be waiting to finish.
                pending_template_switch(repo_root, cfg, &records_dir)?
            }
            other => other?,
        },
    };

    let rec = parse_adr_file(repo_root, &src_path)?;
    if new_status == AdrStatus::Accepted && is_live_template_decision(&rec) {
        // An earlier `accept` stopped after writing this record: finish the switch.
        let mut report = finish_template_switch(repo_root, cfg, &rec)?;
        report.action = "accept".to_string();
        return Ok(report);
    }
    if rec.frontmatter.status != AdrStatus::Proposed {
        return Err(LifecycleError::InvalidStateTransition {
            id_or_path: rec.file_path,
            current_status: rec.frontmatter.status.as_str().to_string(),
            attempted_action: new_status.as_str().to_string(),
            hint: "Only proposed ADRs can be accepted or rejected.".to_string(),
        });
    }

    if new_status == AdrStatus::Accepted && rec.frontmatter.decides.as_deref() == Some("template") {
        // The draft may have been hand-edited: refuse before any file is written.
        check_template_choice(repo_root, cfg, rec.frontmatter.template.as_deref())?;
        if repo_root.join(".adr").exists() && !repo_root.join(".adr.toml").exists() {
            return Err(LifecycleError::InvalidInput {
                message: "A legacy `.adr` file configures this repository, so the template cannot be recorded."
                    .to_string(),
                hint: "Create `.adr.toml` (or run `adrkeep config set default_archetype <name>`), then accept again."
                    .to_string(),
            });
        }
    }

    let dest_path = if rec.numeric_id.is_some() {
        src_path.clone()
    } else {
        let next_num = next_numeric_id(&records_dir)?;
        let slug = non_empty_slug(&rec);
        records_dir.join(format!("{next_num:04}-{slug}.md"))
    };
    if dest_path != src_path && dest_path.exists() {
        return Err(LifecycleError::DuplicateId {
            numeric_id: dest_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string(),
            path: rel_path(repo_root, &dest_path),
        });
    }

    let raw = read_str(&src_path)?;
    let patch = MutationPatch {
        status: Some(new_status),
        date: Some(today_iso()),
        ..Default::default()
    };
    let updated = apply_patch(&raw, rec.format_version, &patch, &rec.file_path)?;
    // Write the numbered destination first, then unlink `XXXX-<slug>.md` so a crash
    // or disk error never leaves both files missing.
    let written = if dest_path == src_path {
        atomic_write_rel(repo_root, &dest_path, &updated)?
    } else {
        create_new_rel(repo_root, &dest_path, Some(&src_path), &updated)?
    };
    let mut affected = vec![written];
    let mut removed = Vec::new();
    if dest_path != src_path {
        fs::remove_file(&src_path).map_err(|source| LifecycleError::Io {
            path: src_path.display().to_string(),
            source,
        })?;
        removed.push(rel_path(repo_root, &src_path));
    }

    let accepted = parse_adr_file(repo_root, &dest_path)?;
    let mut secondary = None;
    if new_status == AdrStatus::Accepted
        && accepted.frontmatter.decides.as_deref() == Some("template")
    {
        let switched = finish_template_switch(repo_root, cfg, &accepted)?;
        affected.extend(switched.affected_files);
        secondary = switched.secondary_record;
    }
    let primary = parse_adr_file(repo_root, &dest_path)?;
    let index_path = refresh_existing_index_if_present(repo_root, &records_dir)?;
    if let Some(ref idx) = index_path {
        affected.push(idx.clone());
    }

    let action = if new_status == AdrStatus::Accepted {
        "accept"
    } else {
        "reject"
    };

    Ok(LifecycleReport {
        action: action.to_string(),
        records_dir: cfg.records_dir.clone(),
        affected_files: affected,
        removed_files: removed,
        primary_record: Some(primary),
        secondary_record: secondary,
        index_path,
        git_branch: None,
        git_commit: None,
        output: None,
    })
}

/// The newest live template record when a switch is unfinished: it is not the configured
/// template, or an older live template record still stands beside it.
fn pending_template_switch(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    records_dir: &Path,
) -> Result<PathBuf, LifecycleError> {
    let mut live: Vec<AdrRecord> = scan_all_records(repo_root, records_dir)?
        .into_iter()
        .filter(is_live_template_decision)
        .collect();
    live.sort_by(|a, b| a.numeric_id.cmp(&b.numeric_id));
    match live.last() {
        Some(newest)
            if live.len() > 1
                || newest.frontmatter.template.as_deref()
                    != Some(cfg.default_archetype.as_str()) =>
        {
            Ok(repo_root.join(&newest.file_path))
        }
        _ => Err(LifecycleError::NoProposedAdr),
    }
}

/// True for an accepted template record whose switch is not complete: it is not yet the
/// configured template, or an older live template record still stands.
fn is_live_template_decision(rec: &AdrRecord) -> bool {
    rec.frontmatter.status == AdrStatus::Accepted
        && rec.frontmatter.decides.as_deref() == Some("template")
        && rec.frontmatter.superseded_by.is_none()
}

/// Completes a template switch in order: supersede the previous live template record, then
/// write `default_archetype` to `.adr.toml` last. Each write is atomic; the sequence is not,
/// and every step is skipped when already done, so re-running `accept` finishes it.
fn finish_template_switch(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    new_rec: &AdrRecord,
) -> Result<LifecycleReport, LifecycleError> {
    let records_dir = repo_root.join(&cfg.records_dir);
    let Some(template) = new_rec.frontmatter.template.clone() else {
        return Err(LifecycleError::InvalidInput {
            message: format!(
                "{} has `decides: template` but no `template`.",
                new_rec.file_path
            ),
            hint: "Add `template: <archetype>` to its frontmatter.".to_string(),
        });
    };
    let new_id = new_rec.numeric_id.clone().unwrap_or_default();
    let mut affected = Vec::new();
    let mut secondary = None;

    let previous = scan_all_records(repo_root, &records_dir)?
        .into_iter()
        .find(|r| {
            is_live_template_decision(r)
                && r.numeric_id.is_some()
                && r.numeric_id != new_rec.numeric_id
                && r.numeric_id.as_deref() < Some(new_id.as_str())
        });
    if let Some(old) = previous {
        let old_id = old.numeric_id.clone().unwrap_or_default();
        // The caller (`transition_proposed`) already holds the records lock.
        let done = supersede_adr_locked(repo_root, cfg, &old_id, &new_id, false)?;
        affected.extend(done.affected_files);
        secondary = done.primary_record;
    }

    let toml_path = repo_root.join(".adr.toml");
    let mut doc: toml_edit::DocumentMut = if toml_path.exists() {
        read_str(&toml_path)?
            .parse()
            .map_err(|err: toml_edit::TomlError| LifecycleError::InvalidInput {
                message: format!(".adr.toml is not valid TOML: {err}"),
                hint: "Fix .adr.toml, then re-run `adrkeep accept`.".to_string(),
            })?
    } else {
        let mut fresh = toml_edit::DocumentMut::new();
        fresh["records_dir"] = toml_edit::value(cfg.records_dir.as_str());
        fresh
    };
    if doc.get("default_archetype").and_then(|v| v.as_str()) != Some(template.as_str()) {
        doc["default_archetype"] = toml_edit::value(template.as_str());
        affected.push(atomic_write_rel(repo_root, &toml_path, &doc.to_string())?);
    }

    let index_path = refresh_existing_index_if_present(repo_root, &records_dir)?;
    if let Some(ref idx) = index_path {
        affected.push(idx.clone());
    }

    Ok(LifecycleReport {
        action: "accept".to_string(),
        records_dir: cfg.records_dir.clone(),
        affected_files: affected,
        removed_files: Vec::new(),
        primary_record: Some(parse_adr_file(
            repo_root,
            &repo_root.join(&new_rec.file_path),
        )?),
        secondary_record: secondary,
        index_path,
        git_branch: None,
        git_commit: None,
        output: None,
    })
}

/// Transitions an `accepted` ADR to terminal `deprecated` status (`Invariant I3`).
pub fn deprecate_adr(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    target: &str,
    reason: Option<&str>,
) -> Result<LifecycleReport, LifecycleError> {
    if let Some(r) = reason {
        validate_single_line("reason", r)?;
    }
    let records_dir = repo_root.join(&cfg.records_dir);
    let _lock = lock_records(&records_dir)?;
    let path = resolve_adr_target(repo_root, &records_dir, target)?;
    let rec = parse_adr_file(repo_root, &path)?;

    if rec.frontmatter.status != AdrStatus::Accepted {
        return Err(LifecycleError::InvalidStateTransition {
            id_or_path: rec.file_path,
            current_status: rec.frontmatter.status.as_str().to_string(),
            attempted_action: "deprecate".to_string(),
            hint: "Only accepted ADRs can transition to deprecated (Invariant I3).".to_string(),
        });
    }

    let raw = read_str(&path)?;
    let patch = MutationPatch {
        status: Some(AdrStatus::Deprecated),
        date: Some(today_iso()),
        deprecation_reason: reason
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        ..Default::default()
    };
    let updated = apply_patch(&raw, rec.format_version, &patch, &rec.file_path)?;
    let mut affected = vec![atomic_write_rel(repo_root, &path, &updated)?];
    let primary = parse_adr_file(repo_root, &path)?;

    let index_path = refresh_existing_index_if_present(repo_root, &records_dir)?;
    if let Some(ref idx) = index_path {
        affected.push(idx.clone());
    }

    Ok(LifecycleReport {
        action: "deprecate".to_string(),
        records_dir: cfg.records_dir.clone(),
        affected_files: affected,
        removed_files: Vec::new(),
        primary_record: Some(primary),
        secondary_record: None,
        index_path,
        git_branch: None,
        git_commit: None,
        output: None,
    })
}

/// A link [`link_adrs`] can write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    /// `from` changes part of `to`, which stays in force.
    Amends,
    /// `from` and `to` concern each other.
    RelatesTo,
}

impl LinkKind {
    fn key(self) -> &'static str {
        match self {
            Self::Amends => "amends",
            Self::RelatesTo => "relates_to",
        }
    }
}

/// Adds `to_target` to the `amends` or `relates_to` list of `from_target`. Only that record
/// changes; the other direction is derived wherever it is shown.
pub fn link_adrs(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    from_target: &str,
    kind: LinkKind,
    to_target: &str,
) -> Result<LifecycleReport, LifecycleError> {
    let invalid = |message: String, hint: &str| LifecycleError::InvalidInput {
        message,
        hint: hint.to_string(),
    };
    let records_dir = repo_root.join(&cfg.records_dir);
    let _lock = lock_records(&records_dir)?;
    let from_path = resolve_adr_target(repo_root, &records_dir, from_target)?;
    let to_path = resolve_adr_target(repo_root, &records_dir, to_target)?;
    if from_path == to_path {
        return Err(invalid(
            "An ADR cannot be linked to itself.".to_string(),
            "Name two different records.",
        ));
    }
    let from = parse_adr_file(repo_root, &from_path)?;
    let to = parse_adr_file(repo_root, &to_path)?;
    let Some(to_id) = to.numeric_id.clone() else {
        return Err(invalid(
            format!(
                "'{}' has no number yet, so it cannot be linked to.",
                to.file_path
            ),
            "Accept it first; a draft can link to a numbered record.",
        ));
    };
    if from.format_version == FormatVersion::V1Madr2 {
        return Err(invalid(
            format!(
                "'{}' is a MADR 2.1.2 record, which has no field for links.",
                from.file_path
            ),
            "Mention the other record in the text, or keep the link in a frontmatter record.",
        ));
    }
    if kind == LinkKind::Amends && to.frontmatter.status != AdrStatus::Accepted {
        return Err(LifecycleError::InvalidStateTransition {
            id_or_path: to.file_path,
            current_status: to.frontmatter.status.as_str().to_string(),
            attempted_action: "amend".to_string(),
            hint: "Only a decision in force can be amended.".to_string(),
        });
    }
    let mut affected = Vec::new();
    let present = match kind {
        LinkKind::Amends => from.frontmatter.amends.contains(&to_id),
        LinkKind::RelatesTo => from.frontmatter.relates_to.contains(&to_id),
    };
    if !present {
        let raw = read_str(&from_path)?;
        let patch = MutationPatch {
            add_link: Some((kind.key(), to_id)),
            ..Default::default()
        };
        let updated = apply_patch(&raw, from.format_version, &patch, &from.file_path)?;
        affected.push(atomic_write_rel(repo_root, &from_path, &updated)?);
    }
    let index_path = refresh_existing_index_if_present(repo_root, &records_dir)?;
    affected.extend(index_path.clone());
    Ok(LifecycleReport {
        action: "link".to_string(),
        records_dir: cfg.records_dir.clone(),
        affected_files: affected,
        removed_files: Vec::new(),
        primary_record: Some(parse_adr_file(repo_root, &from_path)?),
        secondary_record: Some(to),
        index_path,
        git_branch: None,
        git_commit: None,
        output: None,
    })
}

/// Atomically marks `old_target` as `superseded` by `new_target` with reciprocal
/// `superseded_by` / `supersedes` links (`Invariant I2`).
///
/// Validates both states and checks [`SupersessionGraph::validate_new_edge`] before
/// staging temp files for both records, ensuring cycle or I/O failures leave disk untouched.
pub fn supersede_adr(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    old_target: &str,
    new_target: &str,
    auto_accept_new: bool,
) -> Result<LifecycleReport, LifecycleError> {
    let records_dir = repo_root.join(&cfg.records_dir);
    let _lock = lock_records(&records_dir)?;
    supersede_adr_locked(repo_root, cfg, old_target, new_target, auto_accept_new)
}

// `supersede_adr` for a caller that already holds the records lock.
fn supersede_adr_locked(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    old_target: &str,
    new_target: &str,
    auto_accept_new: bool,
) -> Result<LifecycleReport, LifecycleError> {
    let records_dir = repo_root.join(&cfg.records_dir);
    let old_path = resolve_adr_target(repo_root, &records_dir, old_target)?;
    let new_path = resolve_adr_target(repo_root, &records_dir, new_target)?;
    if old_path == new_path {
        return Err(LifecycleError::DagViolation {
            message: "An ADR cannot supersede itself.".to_string(),
        });
    }

    let all_records = scan_all_records(repo_root, &records_dir)?;
    let old_rec = parse_adr_file(repo_root, &old_path)?;
    let new_rec = parse_adr_file(repo_root, &new_path)?;

    if old_rec.frontmatter.status != AdrStatus::Accepted {
        return Err(LifecycleError::InvalidStateTransition {
            id_or_path: old_rec.file_path,
            current_status: old_rec.frontmatter.status.as_str().to_string(),
            attempted_action: "supersede (old)".to_string(),
            hint: "Only accepted ADRs can be superseded (Invariant I3).".to_string(),
        });
    }
    let Some(old_id) = old_rec.numeric_id.clone() else {
        return Err(LifecycleError::InvalidStateTransition {
            id_or_path: old_rec.file_path,
            current_status: old_rec.frontmatter.status.as_str().to_string(),
            attempted_action: "supersede (old)".to_string(),
            hint: "Assign a numeric ID before superseding this ADR.".to_string(),
        });
    };

    let promoting = auto_accept_new && new_rec.frontmatter.status == AdrStatus::Proposed;
    if new_rec.frontmatter.status != AdrStatus::Accepted && !promoting {
        return Err(LifecycleError::InvalidStateTransition {
            id_or_path: new_rec.file_path,
            current_status: new_rec.frontmatter.status.as_str().to_string(),
            attempted_action: "supersede (new)".to_string(),
            hint: "Accept the new ADR first or pass --accept.".to_string(),
        });
    }

    let (new_id, new_dest_path) = if let Some(ref existing_id) = new_rec.numeric_id {
        (existing_id.clone(), new_path.clone())
    } else {
        let next_num = next_numeric_id(&records_dir)?;
        let assigned = format!("{next_num:04}");
        let dest = records_dir.join(format!("{assigned}-{}.md", non_empty_slug(&new_rec)));
        (assigned, dest)
    };

    // Reject self-loops, existing graph cycles, and reverse edges before any disk writes.
    SupersessionGraph::from_records(&all_records)
        .validate_new_edge(&old_id, &new_id)
        .map_err(|message| LifecycleError::DagViolation { message })?;

    let today = today_iso();
    let old_raw = read_str(&old_path)?;
    let new_raw = read_str(&new_path)?;

    let old_patch = MutationPatch {
        status: Some(AdrStatus::Superseded),
        date: Some(today.clone()),
        superseded_by: Some(new_id.clone()),
        ..Default::default()
    };
    let new_patch = MutationPatch {
        status: if promoting {
            Some(AdrStatus::Accepted)
        } else {
            None
        },
        date: if promoting { Some(today) } else { None },
        add_supersedes: vec![old_id],
        ..Default::default()
    };

    let old_updated = apply_patch(
        &old_raw,
        old_rec.format_version,
        &old_patch,
        &old_rec.file_path,
    )?;
    let new_updated = apply_patch(
        &new_raw,
        new_rec.format_version,
        &new_patch,
        &new_rec.file_path,
    )?;

    // Stage both temp files in `records_dir` before persisting either target.
    ensure_inside_repo(repo_root, &old_path)?;
    ensure_inside_repo(repo_root, &new_dest_path)?;
    let old_tmp =
        stage_temp_file(&old_path, &old_updated).map_err(|source| LifecycleError::Io {
            path: old_path.display().to_string(),
            source,
        })?;
    let new_tmp =
        stage_temp_file_like(&new_dest_path, Some(&new_path), &new_updated).map_err(|source| {
            LifecycleError::Io {
                path: new_dest_path.display().to_string(),
                source,
            }
        })?;

    old_tmp
        .persist(&old_path)
        .map_err(|err| LifecycleError::Io {
            path: old_path.display().to_string(),
            source: err.error,
        })?;
    new_tmp
        .persist(&new_dest_path)
        .map_err(|err| LifecycleError::Io {
            path: new_dest_path.display().to_string(),
            source: err.error,
        })?;

    let mut affected = vec![
        rel_path(repo_root, &old_path),
        rel_path(repo_root, &new_dest_path),
    ];
    let mut removed = Vec::new();
    if new_dest_path != new_path {
        fs::remove_file(&new_path).map_err(|source| LifecycleError::Io {
            path: new_path.display().to_string(),
            source,
        })?;
        removed.push(rel_path(repo_root, &new_path));
    }

    let old_after = parse_adr_file(repo_root, &old_path)?;
    let new_after = parse_adr_file(repo_root, &new_dest_path)?;

    let index_path = refresh_existing_index_if_present(repo_root, &records_dir)?;
    if let Some(ref idx) = index_path {
        affected.push(idx.clone());
    }

    Ok(LifecycleReport {
        action: "supersede".to_string(),
        records_dir: cfg.records_dir.clone(),
        affected_files: affected,
        removed_files: removed,
        primary_record: Some(old_after),
        secondary_record: Some(new_after),
        index_path,
        git_branch: None,
        git_commit: None,
        output: None,
    })
}

/// Renders `<records_dir>/index.md` in memory without writing to disk.
pub fn render_index_preview(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    include_mermaid: bool,
) -> Result<String, LifecycleError> {
    let records_dir = repo_root.join(&cfg.records_dir);
    let paths = discover_adr_files(&records_dir).map_err(|source| LifecycleError::Io {
        path: records_dir.display().to_string(),
        source,
    })?;
    let mut records = Vec::with_capacity(paths.len());
    for path in paths {
        records.push(parse_adr_file(repo_root, &path)?);
    }
    Ok(index::render_index_markdown(&records, include_mermaid))
}

/// Regenerates `<records_dir>/index.md` and wraps the result in a [`LifecycleReport`].
pub fn build_index_report(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    include_mermaid: bool,
) -> Result<LifecycleReport, LifecycleError> {
    let records_dir = repo_root.join(&cfg.records_dir);
    let idx_rel = write_index_file(repo_root, &records_dir, include_mermaid)?;
    Ok(LifecycleReport {
        action: "index".to_string(),
        records_dir: cfg.records_dir.clone(),
        affected_files: vec![idx_rel.clone()],
        removed_files: Vec::new(),
        primary_record: None,
        secondary_record: None,
        index_path: Some(idx_rel),
        git_branch: None,
        git_commit: None,
        output: None,
    })
}

/// Renames ADR files whose filename slugs drifted from `# <Title>` (`ADR002` auto-fix).
///
/// Pre-computes all target paths first so duplicate numeric IDs fail cleanly before
/// any file on disk is moved.
pub fn sync_filenames(
    repo_root: &Path,
    cfg: &ResolvedConfig,
) -> Result<LifecycleReport, LifecycleError> {
    sync_filenames_for(repo_root, cfg, None)
}

pub fn sync_filenames_for(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    target: Option<&str>,
) -> Result<LifecycleReport, LifecycleError> {
    let records_dir = repo_root.join(&cfg.records_dir);
    let _lock = lock_records(&records_dir)?;
    let target_canon = match target {
        Some(q) => Some(resolve_adr_target(repo_root, &records_dir, q)?),
        None => None,
    };
    let paths = discover_adr_files(&records_dir).map_err(|source| LifecycleError::Io {
        path: records_dir.display().to_string(),
        source,
    })?;

    let mut plans = Vec::new();
    let mut destinations = BTreeSet::new();
    let mut numeric_ids = BTreeSet::new();
    for path in paths {
        let rec = parse_adr_file(repo_root, &path)?;
        let prefix = if let Some(ref id) = rec.numeric_id {
            if !numeric_ids.insert(id.clone()) {
                return Err(LifecycleError::DuplicateId {
                    numeric_id: id.clone(),
                    path: rel_path(repo_root, &path),
                });
            }
            id.as_str()
        } else if rec.is_draft_xxxx {
            "XXXX"
        } else {
            continue;
        };
        // adr-tools names files by its own rules, so Nygard names are left alone.
        let slug = if rec.format_version == FormatVersion::Nygard
            || crate::slug::slug_matches_title(&rec.slug, &rec.title)
        {
            rec.slug.clone()
        } else {
            crate::slug::title_slug(&rec.title)
        };
        if slug.is_empty() {
            return Err(LifecycleError::InvalidInput {
                message: format!(
                    "title of '{}' has no characters usable in a filename",
                    rel_path(repo_root, &path)
                ),
                hint: "Give the ADR a title with letters or digits.".to_string(),
            });
        }
        let target_name = format!("{prefix}-{slug}.md");
        let dest = records_dir.join(target_name);
        if !destinations.insert(dest.clone()) {
            return Err(LifecycleError::DuplicateId {
                numeric_id: prefix.to_string(),
                path: rel_path(repo_root, &dest),
            });
        }
        let is_selected = match &target_canon {
            Some(sel) => sel == &path,
            None => true,
        };
        let dest_cmp = dest.canonicalize().unwrap_or_else(|_| dest.clone());
        let path_cmp = path.canonicalize().unwrap_or_else(|_| path.clone());
        if is_selected && dest_cmp != path_cmp {
            plans.push((path, dest));
        }
    }

    // Never overwrite a file that is not itself being renamed away: an unselected
    // ADR (targeted sync) or a stray file at the destination would be lost (#51).
    let canonical = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let moving: BTreeSet<PathBuf> = plans.iter().map(|(src, _)| canonical(src)).collect();
    if let Some((_, dest)) = plans
        .iter()
        .find(|(_, dest)| dest.exists() && !moving.contains(&canonical(dest)))
    {
        return Err(LifecycleError::AlreadyExists {
            path: rel_path(repo_root, dest),
        });
    }

    let mut affected = Vec::new();
    let mut removed = Vec::new();
    // Read every source before writing anything, so renames that swap or cycle
    // between files cannot overwrite content that has not been read yet.
    let staged = plans
        .iter()
        .map(|(src, dest)| Ok((src, dest, read_str(src)?)))
        .collect::<Result<Vec<_>, LifecycleError>>()?;
    // Stage every output (containment, read-only and permission checks included) before
    // persisting any, so a failure part-way leaves every source file unchanged.
    let mut temps = Vec::with_capacity(staged.len());
    for (src, dest, content) in &staged {
        ensure_inside_repo(repo_root, dest)?;
        let tmp = stage_temp_file_like(dest, Some(src), content).map_err(|source| {
            LifecycleError::Io {
                path: dest.display().to_string(),
                source,
            }
        })?;
        temps.push((tmp, *dest));
    }
    for (tmp, dest) in temps {
        tmp.persist(dest).map_err(|err| LifecycleError::Io {
            path: dest.display().to_string(),
            source: err.error,
        })?;
        affected.push(rel_path(repo_root, dest));
    }
    // Compare canonical paths: sources may come back resolved through a symlink
    // (e.g. macOS /var -> /private/var) while destinations are built unresolved.
    let planned_dests: BTreeSet<PathBuf> = plans.iter().map(|(_, dest)| canonical(dest)).collect();
    for (src, _, _) in &staged {
        if planned_dests.contains(&canonical(src)) {
            continue;
        }
        fs::remove_file(src).map_err(|source| LifecycleError::Io {
            path: src.display().to_string(),
            source,
        })?;
        removed.push(rel_path(repo_root, src));
    }

    let index_path = refresh_existing_index_if_present(repo_root, &records_dir)?;
    if let Some(ref idx) = index_path {
        affected.push(idx.clone());
    }

    Ok(LifecycleReport {
        action: "sync".to_string(),
        records_dir: cfg.records_dir.clone(),
        affected_files: affected,
        removed_files: removed,
        primary_record: None,
        secondary_record: None,
        index_path,
        git_branch: None,
        git_commit: None,
        output: None,
    })
}

/// Converts Format v1 (`MADR 2.1.2`) ADR files into Format v2 YAML frontmatter in-place.
///
/// When `dry_run` is `true`, planned file migrations are reported in `output` without
/// mutating ADR files or refreshing `index.md`.
pub fn migrate_records(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    target: Option<&str>,
    all: bool,
    dry_run: bool,
) -> Result<LifecycleReport, LifecycleError> {
    let records_dir = repo_root.join(&cfg.records_dir);
    let paths = if let Some(q) = target {
        vec![resolve_adr_target(repo_root, &records_dir, q)?]
    } else if all {
        discover_adr_files(&records_dir).map_err(|source| LifecycleError::Io {
            path: records_dir.display().to_string(),
            source,
        })?
    } else {
        return Err(LifecycleError::InvalidInput {
            message: "Specify an ADR target or pass --all to migrate Format v1 records."
                .to_string(),
            hint: "Run `adrkeep migrate --all --json` or `adrkeep migrate <id_or_path>`."
                .to_string(),
        });
    };

    let mut affected = Vec::new();
    let mut planned = Vec::new();
    let mut primary_record = None;
    for path in paths {
        let rec = parse_adr_file(repo_root, &path)?;
        if rec.format_version == FormatVersion::V1Madr2 {
            let raw = read_str(&path)?;
            let migrated = migrate_v1_to_v2(&raw, &rec.file_path)?;
            if dry_run {
                planned.push(format!(
                    "- {} ({} -> {} bytes)",
                    rec.file_path,
                    raw.len(),
                    migrated.len()
                ));
                affected.push(rec.file_path.clone());
                if primary_record.is_none() {
                    primary_record = Some(rec);
                }
            } else {
                affected.push(atomic_write_rel(repo_root, &path, &migrated)?);
                let parsed = parse_adr_file(repo_root, &path)?;
                if primary_record.is_none() {
                    primary_record = Some(parsed);
                }
            }
        }
    }

    let index_path = if dry_run {
        None
    } else {
        let refreshed = refresh_existing_index_if_present(repo_root, &records_dir)?;
        if let Some(ref idx) = refreshed {
            affected.push(idx.clone());
        }
        refreshed
    };

    let output = if dry_run {
        if planned.is_empty() {
            Some("Dry run: 0 Format v1 records require migration.".to_string())
        } else {
            Some(format!(
                "Dry run: {} record(s) would be migrated:\n{}",
                planned.len(),
                planned.join("\n")
            ))
        }
    } else {
        None
    };

    Ok(LifecycleReport {
        action: "migrate".to_string(),
        records_dir: cfg.records_dir.clone(),
        affected_files: affected,
        removed_files: Vec::new(),
        primary_record,
        secondary_record: None,
        index_path,
        git_branch: None,
        git_commit: None,
        output,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use tempfile::TempDir;

    fn write_draft(dir: &Path, name: &str, title: &str, body: &str) {
        let adr_dir = dir.join("docs/adr");
        fs::create_dir_all(&adr_dir).expect("mkdir");
        fs::write(
            adr_dir.join(name),
            format!("---\nstatus: proposed\ndate: 2026-12-01\n---\n\n# {title}\n\n{body}\n"),
        )
        .expect("write");
    }

    // Issue #6.2: swapping two drafts' titles must not destroy either file.
    #[test]
    fn sync_swap_preserves_both_files() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        write_draft(dir.path(), "XXXX-a.md", "B", "body-of-a");
        write_draft(dir.path(), "XXXX-b.md", "A", "body-of-b");
        sync_filenames(dir.path(), &cfg).expect("sync");
        let a = fs::read_to_string(dir.path().join("docs/adr/XXXX-a.md")).expect("a");
        let b = fs::read_to_string(dir.path().join("docs/adr/XXXX-b.md")).expect("b");
        assert!(a.contains("# A") && a.contains("body-of-b"), "{a}");
        assert!(b.contains("# B") && b.contains("body-of-a"), "{b}");
    }

    #[cfg(unix)]
    #[test]
    fn sync_failure_part_way_leaves_every_file_unchanged() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        write_draft(dir.path(), "XXXX-a.md", "Q", "body-of-a");
        write_draft(dir.path(), "XXXX-b.md", "C", "body-of-b");
        write_draft(dir.path(), "XXXX-c.md", "B", "body-of-c");
        let adr = dir.path().join("docs/adr");
        fs::set_permissions(adr.join("XXXX-c.md"), fs::Permissions::from_mode(0o444))
            .expect("chmod");
        sync_filenames(dir.path(), &cfg).expect_err("read-only swap partner");
        assert!(!adr.join("XXXX-q.md").exists(), "nothing may be persisted");
        let b = fs::read_to_string(adr.join("XXXX-b.md")).expect("b");
        assert!(b.contains("body-of-b"), "{b}");
    }

    // macOS temp dirs live behind a symlink (/var -> /private/var); a swap must
    // still keep both files when the repo root is reached through a symlink.
    #[cfg(unix)]
    #[test]
    fn sync_swap_preserves_both_files_through_symlinked_root() {
        let real = TempDir::new().expect("tempdir");
        let links = TempDir::new().expect("tempdir");
        let root = links.path().join("repo");
        std::os::unix::fs::symlink(real.path(), &root).expect("symlink");
        let cfg = ResolvedConfig::load(&root, &BTreeMap::new()).expect("cfg");
        write_draft(&root, "XXXX-a.md", "B", "body-of-a");
        write_draft(&root, "XXXX-b.md", "A", "body-of-b");
        sync_filenames(&root, &cfg).expect("sync");
        let a = fs::read_to_string(root.join("docs/adr/XXXX-a.md")).expect("a");
        let b = fs::read_to_string(root.join("docs/adr/XXXX-b.md")).expect("b");
        assert!(a.contains("body-of-b") && b.contains("body-of-a"));
    }

    // Issue #53: `accept XXXX` names the lone draft, as pyadr users type it.
    #[test]
    fn accept_xxxx_resolves_the_lone_draft() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        write_draft(dir.path(), "XXXX-use-d.md", "Use D", "body-of-d");
        let rep = transition_proposed(dir.path(), &cfg, Some("XXXX"), AdrStatus::Accepted)
            .expect("accept XXXX");
        assert!(
            rep.affected_files
                .iter()
                .any(|f| f.ends_with("0001-use-d.md")),
            "{rep:?}"
        );
        assert!(!dir.path().join("docs/adr/XXXX-use-d.md").exists());
    }

    // Issue #53: with several drafts, `XXXX` is ambiguous and changes nothing.
    #[test]
    fn accept_xxxx_with_two_drafts_is_ambiguous() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        write_draft(dir.path(), "XXXX-a.md", "A", "body-of-a");
        write_draft(dir.path(), "XXXX-b.md", "B", "body-of-b");
        let err =
            transition_proposed(dir.path(), &cfg, Some("xxxx"), AdrStatus::Rejected).unwrap_err();
        assert!(
            matches!(err, LifecycleError::AmbiguousProposedAdr { .. }),
            "{err:?}"
        );
        assert_eq!(body_markers(dir.path()), ["body-of-a", "body-of-b"]);
    }

    /// Every `body-of-*` marker in the records dir, so a test can assert that
    /// sync moved content around without losing or duplicating any of it.
    fn body_markers(dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(dir.join("docs/adr"))
            .expect("read_dir")
            .flat_map(|e| {
                let text = fs::read_to_string(e.expect("entry").path()).unwrap_or_default();
                text.split_whitespace()
                    .filter(|w| w.starts_with("body-of-"))
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .collect();
        out.sort();
        out
    }

    // Issue #51: a targeted sync must not overwrite an unselected ADR that
    // already sits at the selected ADR's new filename.
    #[test]
    fn targeted_sync_refuses_to_overwrite_unselected_adr() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        write_draft(dir.path(), "XXXX-a.md", "B", "body-of-a");
        write_draft(dir.path(), "XXXX-b.md", "A", "body-of-b");
        let before_a = fs::read(dir.path().join("docs/adr/XXXX-a.md")).expect("a");
        let before_b = fs::read(dir.path().join("docs/adr/XXXX-b.md")).expect("b");
        let err = sync_filenames_for(dir.path(), &cfg, Some("docs/adr/XXXX-a.md")).unwrap_err();
        assert!(
            matches!(err, LifecycleError::AlreadyExists { .. }),
            "{err:?}"
        );
        assert_eq!(
            fs::read(dir.path().join("docs/adr/XXXX-a.md")).expect("a"),
            before_a
        );
        assert_eq!(
            fs::read(dir.path().join("docs/adr/XXXX-b.md")).expect("b"),
            before_b
        );
        assert_eq!(body_markers(dir.path()), ["body-of-a", "body-of-b"]);
    }

    // Issue #6.2: duplicate numeric IDs with different titles fail with ADR001 and change nothing.
    #[test]
    fn sync_rejects_duplicate_numeric_ids() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        write_draft(dir.path(), "0001-foo.md", "Foo", "x");
        write_draft(dir.path(), "0001-bar.md", "Bar renamed", "y");
        let err = sync_filenames(dir.path(), &cfg).unwrap_err();
        assert!(matches!(err, LifecycleError::DuplicateId { .. }), "{err:?}");
        assert!(dir.path().join("docs/adr/0001-bar.md").exists());
    }

    // Issue #6.2: a title that slugifies to nothing must not produce `0001-.md`.
    #[test]
    fn sync_rejects_empty_slug() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        write_draft(dir.path(), "XXXX-a.md", "!!!", "x");
        assert!(sync_filenames(dir.path(), &cfg).is_err());
        assert!(dir.path().join("docs/adr/XXXX-a.md").exists());
        assert!(!dir.path().join("docs/adr/XXXX-.md").exists());
    }

    #[test]
    fn full_lifecycle_enforces_invariants_and_zero_mutation_on_cycle() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");

        let init = init_repo(dir.path(), &cfg, FormatVersion::V2Frontmatter, true).expect("init");
        assert!(init
            .affected_files
            .iter()
            .any(|f| f.ends_with("0000-record-architecture-decisions.md")));

        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("reload");
        let p1 = propose_adr(
            dir.path(),
            &cfg,
            "Use Postgres",
            &DraftInput::default(),
            None,
        )
        .expect("propose 1");
        assert!(p1.primary_record.as_ref().unwrap().is_draft_xxxx);

        let a1 =
            transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).expect("accept 1");
        assert_eq!(
            a1.primary_record.as_ref().unwrap().numeric_id.as_deref(),
            Some("0002")
        );

        let p2 = propose_adr(dir.path(), &cfg, "Use SQLite", &DraftInput::default(), None)
            .expect("propose 2");
        assert!(p2.primary_record.as_ref().unwrap().is_draft_xxxx);

        let sup = supersede_adr(dir.path(), &cfg, "0002", "XXXX-use-sqlite", true)
            .expect("supersede with --accept");
        assert_eq!(
            sup.primary_record.as_ref().unwrap().frontmatter.status,
            AdrStatus::Superseded
        );
        assert_eq!(
            sup.primary_record
                .as_ref()
                .unwrap()
                .frontmatter
                .superseded_by
                .as_deref(),
            Some("0003")
        );
        assert_eq!(
            sup.secondary_record
                .as_ref()
                .unwrap()
                .frontmatter
                .supersedes,
            vec!["0002"]
        );

        // Terminal invariant I3: cannot deprecate already-superseded 0001
        let err_dep = deprecate_adr(dir.path(), &cfg, "0002", Some("too late")).unwrap_err();
        assert_eq!(err_dep.to_diagnostic().code, "INVALID_STATE_TRANSITION");

        // Cyclic supersession rejection leaves 0002 untouched
        let err_cyc = supersede_adr(dir.path(), &cfg, "0002", "0001", false).unwrap_err();
        assert_eq!(err_cyc.to_diagnostic().code, "INVALID_STATE_TRANSITION");
    }

    #[test]
    fn template_decision_switches_template_and_accept_is_resumable() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        init_repo(dir.path(), &cfg, FormatVersion::V2Frontmatter, true).expect("init");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("reload");
        assert!(dir
            .path()
            .join("docs/adr/0001-use-default-as-the-adr-template.md")
            .is_file());

        let missing = propose_adr(
            dir.path(),
            &cfg,
            "Switch",
            &DraftInput {
                archetype: Some("template-decision".to_string()),
                ..DraftInput::default()
            },
            None,
        )
        .unwrap_err();
        assert_eq!(missing.to_diagnostic().code, "INVALID_INPUT");

        propose_adr(
            dir.path(),
            &cfg,
            "Use madr-4 as the ADR template",
            &DraftInput {
                archetype: Some("template-decision".to_string()),
                template: Some("madr-4".to_string()),
                ..DraftInput::default()
            },
            None,
        )
        .expect("propose");
        let done =
            transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).expect("accept");
        assert_eq!(
            done.primary_record.unwrap().numeric_id.as_deref(),
            Some("0002")
        );
        let toml = fs::read_to_string(dir.path().join(".adr.toml")).unwrap();
        assert!(toml.contains("default_archetype = \"madr-4\""), "{toml}");
        let old = fs::read_to_string(
            dir.path()
                .join("docs/adr/0001-use-default-as-the-adr-template.md"),
        )
        .unwrap();
        assert!(old.contains("status: superseded"), "{old}");

        // Simulate a crash after the new ADR but before config: put the config back.
        fs::write(
            dir.path().join(".adr.toml"),
            toml.replace("madr-4", "default"),
        )
        .unwrap();
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("reload stale");
        transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).expect("resume");
        let healed = fs::read_to_string(dir.path().join(".adr.toml")).unwrap();
        assert!(
            healed.contains("default_archetype = \"madr-4\""),
            "{healed}"
        );
        // Fully switched: a further accept has nothing to resume.
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("reload");
        assert!(matches!(
            transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).unwrap_err(),
            LifecycleError::NoProposedAdr
        ));
    }

    fn init_default(dir: &TempDir) -> ResolvedConfig {
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        init_repo(dir.path(), &cfg, FormatVersion::V2Frontmatter, true).expect("init");
        ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("reload")
    }

    fn propose_template(dir: &TempDir, cfg: &ResolvedConfig, template: &str) {
        propose_adr(
            dir.path(),
            cfg,
            &format!("Use {template} as the ADR template"),
            &DraftInput {
                archetype: Some("template-decision".to_string()),
                template: Some(template.to_string()),
                deciders: vec!["Ana".to_string()],
                affects: vec!["docs/**".to_string()],
                review_after: Some("2027-06-01".to_string()),
                ..DraftInput::default()
            },
            None,
        )
        .expect("propose template");
    }

    #[test]
    fn template_decision_frontmatter_round_trips() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = init_default(&dir);
        propose_template(&dir, &cfg, "madr-4");
        let report = transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).unwrap();
        let fm = report.primary_record.unwrap().frontmatter;
        assert_eq!(fm.decides.as_deref(), Some("template"));
        assert_eq!(fm.template.as_deref(), Some("madr-4"));
        assert_eq!(fm.deciders, vec!["Ana"]);
        assert_eq!(fm.affects, vec!["docs/**"]);
        assert_eq!(fm.review_after.as_deref(), Some("2027-06-01"));
        assert_eq!(fm.supersedes, vec!["0001"]);
    }

    #[test]
    fn accept_rejects_an_edited_unknown_template_before_writing() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = init_default(&dir);
        propose_template(&dir, &cfg, "madr-4");
        let draft = dir
            .path()
            .join("docs/adr/XXXX-use-madr-4-as-the-adr-template.md");
        let edited = fs::read_to_string(&draft)
            .unwrap()
            .replace("template: madr-4", "template: nope");
        fs::write(&draft, edited).unwrap();
        assert!(transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).is_err());
        assert!(draft.is_file(), "draft must stay untouched");
        let live = fs::read_to_string(
            dir.path()
                .join("docs/adr/0001-use-default-as-the-adr-template.md"),
        )
        .unwrap();
        assert!(live.contains("status: accepted"));
    }

    #[test]
    fn accept_creates_adr_toml_when_the_repo_has_none() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = init_default(&dir);
        propose_template(&dir, &cfg, "madr-4");
        fs::remove_file(dir.path().join(".adr.toml")).unwrap();
        transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).expect("accept");
        let toml = fs::read_to_string(dir.path().join(".adr.toml")).unwrap();
        assert!(toml.contains("default_archetype = \"madr-4\""), "{toml}");
    }

    #[test]
    fn resume_finds_a_switch_whose_config_already_matches() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = init_default(&dir);
        propose_template(&dir, &cfg, "madr-4");
        transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).unwrap();
        // Undo the supersession of 0001 only: config still says madr-4, two records are live.
        let old = dir
            .path()
            .join("docs/adr/0001-use-default-as-the-adr-template.md");
        let raw = fs::read_to_string(&old).unwrap();
        let reverted = raw
            .replace("status: superseded", "status: accepted")
            .replace("superseded_by: '0002'\n", "");
        fs::write(&old, reverted).unwrap();
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).unwrap();
        transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).expect("resume");
        let healed = fs::read_to_string(&old).unwrap();
        assert!(healed.contains("status: superseded"), "{healed}");
    }

    #[test]
    fn init_on_an_existing_log_names_the_remedy_and_v1_writes_no_axiom() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        let records = dir.path().join("docs/adr");
        fs::create_dir_all(&records).unwrap();
        fs::write(
            records.join("0003-keep.md"),
            "---\nstatus: accepted\ndate: 2026-01-01\n---\n\n# Keep\n",
        )
        .unwrap();
        let rep = init_repo(dir.path(), &cfg, FormatVersion::V2Frontmatter, true).unwrap();
        assert!(rep
            .output
            .unwrap()
            .contains("propose --type template-decision"));
        assert!(!records
            .join("0001-use-default-as-the-adr-template.md")
            .exists());

        let v1 = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(v1.path(), &BTreeMap::new()).expect("cfg");
        init_repo(v1.path(), &cfg, FormatVersion::V1Madr2, false).unwrap();
        let mut names: Vec<String> = fs::read_dir(v1.path().join("docs/adr"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec![
                "0000-record-architecture-decisions.md",
                "index.md",
                "template.md"
            ]
        );
    }

    #[test]
    fn accept_ambiguity_and_terminal_rejection_work_cleanly() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        assert!(matches!(
            transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).unwrap_err(),
            LifecycleError::NoProposedAdr
        ));

        propose_adr(
            dir.path(),
            &cfg,
            "First Draft",
            &DraftInput::default(),
            None,
        )
        .unwrap();
        propose_adr(
            dir.path(),
            &cfg,
            "Second Draft",
            &DraftInput::default(),
            None,
        )
        .unwrap();
        assert!(matches!(
            transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).unwrap_err(),
            LifecycleError::AmbiguousProposedAdr { .. }
        ));

        let rej = transition_proposed(
            dir.path(),
            &cfg,
            Some("XXXX-first-draft"),
            AdrStatus::Rejected,
        )
        .expect("reject");
        assert_eq!(
            rej.primary_record.as_ref().unwrap().numeric_id.as_deref(),
            Some("0001")
        );
        let err_reaccept =
            transition_proposed(dir.path(), &cfg, Some("0001"), AdrStatus::Accepted).unwrap_err();
        assert_eq!(
            err_reaccept.to_diagnostic().code,
            "INVALID_STATE_TRANSITION"
        );
    }

    #[test]
    fn init_repo_escapes_backslashes_and_sync_filenames_for_targets_single_adr() {
        let dir = TempDir::new().expect("tempdir");
        let mut cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        cfg.records_dir = r"docs\adr".to_string();

        init_repo(dir.path(), &cfg, FormatVersion::V2Frontmatter, true).expect("init with \\");
        let reloaded = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("reload toml");
        assert_eq!(reloaded.records_dir, r"docs\adr");

        let dir2 = TempDir::new().expect("tempdir 2");
        let mut cfg2 = ResolvedConfig::load(dir2.path(), &BTreeMap::new()).expect("cfg2");
        cfg2.records_dir = "docs/adr".to_string();
        let records = dir2.path().join("docs/adr");
        fs::create_dir_all(&records).expect("mkdir");
        fs::write(
            records.join("0001-wrong-slug.md"),
            "---\nstatus: accepted\ndate: 2026-01-01\n---\n\n# First Decision\n",
        )
        .expect("write 1");
        fs::write(
            records.join("0002-also-wrong.md"),
            "---\nstatus: accepted\ndate: 2026-01-02\n---\n\n# Second Decision\n",
        )
        .expect("write 2");

        let rep = sync_filenames_for(dir2.path(), &cfg2, Some("1")).expect("sync single");
        assert_eq!(rep.affected_files, vec!["docs/adr/0001-first-decision.md"]);
        assert_eq!(rep.removed_files, vec!["docs/adr/0001-wrong-slug.md"]);
        assert!(records.join("0002-also-wrong.md").is_file());
    }

    #[test]
    fn migrate_dry_run_previews_without_mutating_files() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        let records = dir.path().join(&cfg.records_dir);
        std::fs::create_dir_all(&records).expect("mkdir");
        let legacy = "# 1. Legacy Decision\n\n* Status: accepted\n* Date: 2026-01-01\n\n## Context\n\nOld format\n";
        let path = records.join("0001-legacy-decision.md");
        std::fs::write(&path, legacy).expect("write");

        let preview = migrate_records(dir.path(), &cfg, None, true, true).expect("dry run");
        assert_eq!(
            preview.affected_files,
            vec!["docs/adr/0001-legacy-decision.md"]
        );
        assert!(preview
            .output
            .as_deref()
            .unwrap_or("")
            .contains("Dry run: 1 record(s) would be migrated"));
        assert_eq!(std::fs::read_to_string(&path).expect("read"), legacy);
    }

    // Issue #76: parallel accepts must never hand out the same number.
    // @req:dual-parser/id-allocation-is-serialized
    #[test]
    fn concurrent_accepts_assign_unique_ids() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        for i in 0..12 {
            propose_adr(
                dir.path(),
                &cfg,
                &format!("Parallel {i}"),
                &DraftInput::default(),
                None,
            )
            .expect("propose");
        }
        std::thread::scope(|scope| {
            for i in 0..12 {
                let (root, cfg) = (dir.path(), &cfg);
                scope.spawn(move || {
                    transition_proposed(
                        root,
                        cfg,
                        Some(&format!("XXXX-parallel-{i}")),
                        AdrStatus::Accepted,
                    )
                    .expect("accept");
                });
            }
        });
        let ids: Vec<String> = discover_adr_files(&dir.path().join("docs/adr"))
            .expect("discover")
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy()[..4].to_string())
            .collect();
        let unique: BTreeSet<&String> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "{ids:?}");
        assert!(!dir
            .path()
            .join("docs/adr")
            .join(lock::LOCK_FILE_NAME)
            .exists());
    }

    // Issue #73: titles and reasons cannot smuggle metadata lines or escapes.
    #[test]
    fn control_characters_are_rejected_in_single_line_fields() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        for title in [
            "Line one\n* Status: accepted",
            "Red \u{1b}[31m",
            "C1 \u{9b}x",
        ] {
            let err = propose_adr(dir.path(), &cfg, title, &DraftInput::default(), None)
                .expect_err("control char");
            assert_eq!(err.exit_code(), 2, "{title:?}");
        }
        let multi = DraftInput {
            context: Some("line one\nline two\twith tab".to_string()),
            ..Default::default()
        };
        propose_adr(dir.path(), &cfg, "Multi line ok", &multi, None).expect("newlines in body");
        let bad_list = DraftInput {
            tags: vec!["a\nb".to_string()],
            ..Default::default()
        };
        assert!(propose_adr(dir.path(), &cfg, "Bad tag", &bad_list, None).is_err());
        assert!(validate_single_line("reason", "bye\n* Status: accepted").is_err());
        assert!(validate_text("body", "a\r\nb\tc\n", true).is_ok());
        assert!(validate_text("body", "safe\rspoof", true).is_err());
    }

    // Issue #85: a records_dir swapped for an outside symlink after config load is refused
    // at write time.
    // @req:dual-parser/write-time-containment-re-check
    #[cfg(unix)]
    #[test]
    fn writes_recheck_containment_after_a_symlink_swap() {
        let dir = TempDir::new().expect("tempdir");
        let outside = TempDir::new().expect("outside");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        std::os::unix::fs::symlink(outside.path(), dir.path().join("docs")).expect("swap");
        let err = propose_adr(dir.path(), &cfg, "Escape", &DraftInput::default(), None)
            .expect_err("outside write");
        assert_eq!(err.exit_code(), 2);
        assert!(!outside.path().join("adr/XXXX-escape.md").exists());
    }
}
