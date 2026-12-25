//! CLI handlers for ADR lifecycle commands (`init`, `propose`, `accept`, `reject`,
//! `deprecate`, `supersede`, `index`, `sync`, `migrate`, `commit`).
//!
//! Coordinates `adrkeep-core` mutations with `git-adr` persona automation
//! (branch creation, staging, and standardized commits) and uniform `--json`
//! `CliEnvelope` rendering.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use adrkeep_core::config::ResolvedConfig;
use adrkeep_core::git::{GitClient, GitError};
use adrkeep_core::lifecycle::{
    build_index_report, deprecate_adr, init_repo, link_adrs, migrate_records, propose_adr,
    supersede_adr, sync_filenames, transition_proposed, validate_proposal, DraftInput,
    LifecycleError, LinkKind,
};
use adrkeep_core::models::{
    AdrStatus, AuditSeverity, CliEnvelope, Diagnostic, FormatVersion, InvocationPersona,
    LifecycleReport,
};
use adrkeep_core::slug::slugify;
use adrkeep_core::templates::resolve_archetype;
use adrkeep_core::text::terminal_safe;
use clap::Args;

use crate::commands_compat::{
    commit_new_repository, prepare_legacy_init, pyadr_commit_message, LegacyInitArgs,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct CmdContext<'a> {
    pub(crate) repo_root: &'a Path,
    pub(crate) cfg: &'a ResolvedConfig,
    pub(crate) persona: InvocationPersona,
    pub(crate) json_mode: bool,
}

#[derive(Debug, Clone, Copy, Args)]
pub(crate) struct GitStageCommitArgs {
    /// Stage changed/removed ADR files in git
    #[arg(long)]
    pub(crate) stage: bool,
    /// Skip automatic git staging (for git-adr persona)
    #[arg(long)]
    pub(crate) no_stage: bool,
    /// Create a standardized git commit for the ADR change
    #[arg(long, short = 'c')]
    pub(crate) commit: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct GitOpts {
    pub(crate) branch: bool,
    pub(crate) no_branch: bool,
    pub(crate) stage: bool,
    pub(crate) no_stage: bool,
    pub(crate) commit: bool,
}

impl From<GitStageCommitArgs> for GitOpts {
    fn from(v: GitStageCommitArgs) -> Self {
        Self {
            branch: false,
            no_branch: false,
            stage: v.stage,
            no_stage: v.no_stage,
            commit: v.commit,
        }
    }
}

pub(crate) fn print_json_envelope<T: serde::Serialize>(envelope: &CliEnvelope<T>) {
    match serde_json::to_string_pretty(envelope) {
        Ok(rendered) => println!("{rendered}"),
        Err(err) => eprintln!("failed to serialize JSON output: {err}"),
    }
}

pub(crate) fn emit_diagnostics(
    command: &str,
    exit_code: i32,
    json_mode: bool,
    diagnostics: Vec<Diagnostic>,
) -> ExitCode {
    if json_mode {
        let env: CliEnvelope<serde_json::Value> =
            CliEnvelope::failure(command, exit_code, diagnostics);
        print_json_envelope(&env);
    } else {
        for diag in diagnostics {
            let message = terminal_safe(&diag.message);
            let file_path = diag.file_path.as_deref().map(terminal_safe);
            match (file_path, diag.line_start) {
                (Some(path), Some(line)) => {
                    eprintln!("error [{}] {path}:{line}: {message}", diag.code);
                }
                (Some(path), None) => {
                    eprintln!("error [{}] {path}: {message}", diag.code);
                }
                _ => eprintln!("error [{}]: {message}", diag.code),
            }
        }
    }
    ExitCode::from(exit_code.clamp(1, 255) as u8)
}

pub(crate) fn emit_config_error(
    command: &str,
    json_mode: bool,
    err: &adrkeep_core::config::ConfigError,
) -> ExitCode {
    emit_diagnostics(
        command,
        2,
        json_mode,
        vec![Diagnostic {
            code: "CONFIG_ERROR".to_string(),
            severity: AuditSeverity::Error,
            file_path: None,
            line_start: None,
            line_end: None,
            message: err.to_string(),
            remediation_hint: Some(
                "Check .adr.toml, pyproject.toml [tool.adr], .adr, or .git/config syntax."
                    .to_string(),
            ),
        }],
    )
}

pub(crate) fn emit_lifecycle_result(
    command: &str,
    json_mode: bool,
    result: Result<LifecycleReport, LifecycleError>,
) -> ExitCode {
    match result {
        Ok(rep) => {
            if json_mode {
                print_json_envelope(&CliEnvelope::success(command, rep));
            } else if let Some(ref output) = rep.output {
                println!("{}", terminal_safe(output));
            } else if let Some(ref rec) = rep.primary_record {
                let id_display = rec.numeric_id.as_deref().unwrap_or("XXXX");
                println!(
                    "{}: {id_display} ({}) -> {}",
                    rep.action,
                    rec.frontmatter.status.as_str(),
                    terminal_safe(&rec.file_path)
                );
            } else {
                println!(
                    "{}: {} file(s) updated",
                    rep.action,
                    rep.affected_files.len()
                );
            }
            ExitCode::SUCCESS
        }
        Err(err) => emit_diagnostics(
            command,
            err.exit_code(),
            json_mode,
            vec![err.to_diagnostic()],
        ),
    }
}

fn ensure_explicit_git_repo(ctx: CmdContext<'_>, opts: GitOpts) -> Result<bool, LifecycleError> {
    let git = GitClient::new(ctx.repo_root);
    let inside = git.is_inside_work_tree();
    if (opts.branch || opts.stage || opts.commit) && !inside {
        return Err(LifecycleError::Git(GitError::CommandFailed {
            command: "git rev-parse --is-inside-work-tree".to_string(),
            stderr: "not inside a git repository; pass --no-branch/--no-stage or initialize git"
                .to_string(),
        }));
    }
    Ok(inside)
}

pub(crate) fn finish_git_lifecycle(
    ctx: CmdContext<'_>,
    command: &str,
    opts: GitOpts,
    prechecked_branch: Option<String>,
    mut result: Result<LifecycleReport, LifecycleError>,
) -> ExitCode {
    if let Ok(ref mut rep) = result {
        if let Some(branch) = prechecked_branch {
            rep.git_branch = Some(branch);
        }
        if let Err(err) = apply_git_workflow(ctx, opts, rep) {
            result = Err(err);
        }
    }
    emit_lifecycle_result(command, ctx.json_mode, result)
}

// Applies optional git branch creation, staging, and commit steps after a
// core lifecycle mutation succeeds; silently no-ops outside a git work tree.
fn apply_git_workflow(
    ctx: CmdContext<'_>,
    opts: GitOpts,
    report: &mut LifecycleReport,
) -> Result<(), LifecycleError> {
    let git = GitClient::new(ctx.repo_root);
    if !git.is_inside_work_tree() {
        if opts.branch || opts.stage || opts.commit {
            return Err(LifecycleError::Git(GitError::CommandFailed {
                command: "git rev-parse --is-inside-work-tree".to_string(),
                stderr: "not inside a git repository".to_string(),
            }));
        }
        return Ok(());
    }

    if opts.commit && opts.no_stage {
        // `git commit --only <paths>` always records the working tree, so `--no-stage`
        // cannot keep unstaged edits out of the commit.
        return Err(LifecycleError::InvalidInput {
            message: "--commit cannot be combined with --no-stage".to_string(),
            hint: "Drop --no-stage to commit the ADR files, or drop --commit and commit them yourself."
                .to_string(),
        });
    }
    let should_stage =
        (ctx.persona == InvocationPersona::GitAdr || opts.stage || opts.commit) && !opts.no_stage;
    let targets: Vec<PathBuf> = report
        .affected_files
        .iter()
        .chain(report.removed_files.iter())
        .map(PathBuf::from)
        .collect();
    let refs: Vec<&Path> = targets.iter().map(PathBuf::as_path).collect();
    if should_stage {
        git.stage_paths(&refs)?;
    }

    if opts.commit {
        let subject = match report.primary_record {
            Some(ref rec) if ctx.persona == InvocationPersona::GitAdr => {
                pyadr_commit_message(ctx.cfg, rec)
            }
            Some(ref rec) => {
                let id = rec.numeric_id.as_deref().unwrap_or("XXXX");
                format!("docs(adr): {} {id} {}", report.action, rec.title)
            }
            None => format!("docs(adr): {}", report.action),
        };
        let sha = git.commit_paths(&subject, &refs)?;
        report.git_commit = Some(sha);
    }

    Ok(())
}

/// Initializes ADR storage (`.adr.toml` or legacy `template.md`) and optional agent/MCP files.
pub(crate) fn run_init(
    ctx: CmdContext<'_>,
    format_flag: Option<&str>,
    agents: bool,
    mcp: bool,
    template: Option<&str>,
    legacy: LegacyInitArgs,
) -> ExitCode {
    let mut chosen_cfg = ctx.cfg.clone();
    let format = match format_flag {
        Some(raw) => match raw.trim().to_ascii_lowercase().as_str() {
            "v1" | "v1_madr2" | "madr1" => FormatVersion::V1Madr2,
            "v2" | "v2_frontmatter" => FormatVersion::V2Frontmatter,
            _ => {
                return emit_diagnostics(
                    "init",
                    2,
                    ctx.json_mode,
                    vec![Diagnostic {
                        code: "INVALID_FORMAT".to_string(),
                        severity: AuditSeverity::Error,
                        file_path: None,
                        line_start: None,
                        line_end: None,
                        message: format!("Unsupported ADR format '{raw}'."),
                        remediation_hint: Some("Pass `--format v2` or `--format v1`.".to_string()),
                    }],
                );
            }
        },
        None => {
            if matches!(
                ctx.persona,
                InvocationPersona::Pyadr | InvocationPersona::GitAdr
            ) && !ctx.repo_root.join(".adr.toml").exists()
            {
                FormatVersion::V1Madr2
            } else {
                FormatVersion::V2Frontmatter
            }
        }
    };

    if let Some(name) = template {
        if let Err(code) = apply_template_flag(&ctx, name, format, &mut chosen_cfg) {
            return code;
        }
    }
    if let Err(err) = prepare_legacy_init(ctx, legacy) {
        return emit_lifecycle_result("init", ctx.json_mode, Err(err));
    }
    if legacy.adr_only_repo {
        if let Err(err) =
            ResolvedConfig::set_config_value(ctx.repo_root, "adr-only-repo", "true", true)
        {
            return emit_config_error("init", ctx.json_mode, &err);
        }
        chosen_cfg.adr_only_repo = true;
    }
    let mut result = init_repo(
        ctx.repo_root,
        &chosen_cfg,
        format,
        format == FormatVersion::V2Frontmatter,
    );
    if ctx.persona == InvocationPersona::GitAdr {
        if let Ok(ref mut rep) = result {
            let git = GitClient::new(ctx.repo_root);
            if !git.is_inside_work_tree() {
                if let Err(err) = git.init(&ctx.cfg.base_branch) {
                    return emit_lifecycle_result(
                        "init",
                        ctx.json_mode,
                        Err(LifecycleError::Git(err)),
                    );
                }
                rep.git_branch = Some(ctx.cfg.base_branch.clone());
            }
            if let Err(err) = commit_new_repository(&git, &chosen_cfg, rep, legacy.force) {
                return emit_lifecycle_result("init", ctx.json_mode, Err(err));
            }
        }
    }
    if agents || mcp {
        if let Ok(ref mut rep) = result {
            match adrkeep_core::bootstrap::bootstrap_agent_files(ctx.repo_root, agents, mcp) {
                Ok(boot) => {
                    for f in boot.affected_files {
                        if !rep.affected_files.contains(&f) {
                            rep.affected_files.push(f);
                        }
                    }
                    rep.removed_files.extend(boot.removed_files);
                }
                Err(err) => result = Err(err),
            }
        }
    }
    emit_lifecycle_result("init", ctx.json_mode, result)
}

/// Validates `--template` before any file is written and records it as `default_archetype`.
fn apply_template_flag(
    ctx: &CmdContext<'_>,
    name: &str,
    format: FormatVersion,
    chosen_cfg: &mut ResolvedConfig,
) -> Result<(), ExitCode> {
    let fail = |code: &str, message: String, hint: &str| {
        emit_diagnostics(
            "init",
            2,
            ctx.json_mode,
            vec![Diagnostic {
                code: code.to_string(),
                severity: AuditSeverity::Error,
                file_path: None,
                line_start: None,
                line_end: None,
                message,
                remediation_hint: Some(hint.to_string()),
            }],
        )
    };
    let trimmed = name.trim();
    if resolve_archetype(ctx.repo_root, ctx.cfg, trimmed).is_err() {
        return Err(fail(
            "UNKNOWN_TEMPLATE",
            format!("Unknown template '{name}'."),
            "Pick a name listed by `adrkeep templates list`.",
        ));
    }
    // Only `.adr.toml` can record the choice; refuse layouts where it would be dropped.
    if format != FormatVersion::V2Frontmatter || ctx.repo_root.join(".adr").exists() {
        return Err(fail(
            "TEMPLATE_UNSUPPORTED",
            format!("Cannot record template '{trimmed}' for this repository layout."),
            "Use Format v2 with a `.adr.toml` (no legacy `.adr` file), or omit --template.",
        ));
    }
    if ctx.repo_root.join(".adr.toml").exists() && ctx.cfg.default_archetype != trimmed {
        return Err(fail(
            "TEMPLATE_CONFLICT",
            format!(
                "Repository already configures template '{}'; refusing to change it to '{trimmed}' via init.",
                ctx.cfg.default_archetype
            ),
            "Edit `default_archetype` in .adr.toml, or re-run init in a new repository.",
        ));
    }
    chosen_cfg.default_archetype = trimmed.to_string();
    Ok(())
}

#[derive(Debug, serde::Deserialize, Default)]
#[serde(default)]
struct DraftJsonFile {
    title: Option<String>,
    #[serde(flatten)]
    draft: DraftInput,
}

fn load_draft_file(path: &Path) -> Result<DraftJsonFile, LifecycleError> {
    let raw = fs::read_to_string(path).map_err(|source| LifecycleError::Io {
        path: path.display().to_string(),
        source,
    })?;
    serde_json::from_str(&raw).map_err(|err| LifecycleError::InvalidInput {
        message: format!("Invalid JSON in '{}': {err}", path.display()),
        hint: "Provide valid UTF-8 JSON with optional context/decision/owners/affects keys."
            .to_string(),
    })
}

#[derive(Debug, Clone, Default, Args)]
pub(crate) struct ProposeMetaArgs {
    /// Archetype name (e.g. default, security-waiver, data-contract, vendor-eval, rfc-lite)
    #[arg(long = "type", visible_alias = "archetype")]
    pub(crate) archetype: Option<String>,
    /// Template the record chooses (with `--type template-decision`; see `templates list`)
    #[arg(long)]
    pub(crate) template: Option<String>,
    /// ISO-8601 review_after expiry date (YYYY-MM-DD)
    #[arg(long)]
    pub(crate) review_after: Option<String>,
    /// Owner team/handle (repeatable)
    #[arg(long = "owner")]
    pub(crate) owners: Vec<String>,
    /// Decider name/handle (repeatable)
    #[arg(long = "decider")]
    pub(crate) deciders: Vec<String>,
    /// Tag label (repeatable)
    #[arg(long = "tag")]
    pub(crate) tags: Vec<String>,
    /// Affected file path glob pattern (repeatable)
    #[arg(long = "affects")]
    pub(crate) affects: Vec<String>,
}

pub(crate) fn run_propose(
    ctx: CmdContext<'_>,
    title_parts: &[String],
    from_json: Option<&Path>,
    meta: ProposeMetaArgs,
    opts: GitOpts,
) -> ExitCode {
    let mut loaded = match from_json {
        Some(p) => match load_draft_file(p) {
            Ok(d) => d,
            Err(err) => return emit_lifecycle_result("propose", ctx.json_mode, Err(err)),
        },
        None => DraftJsonFile::default(),
    };

    // CLI scalar flags (`--type`, `--review-after`) override `--from-json`, while
    // repeatable list flags (`--owner`, `--decider`, `--tag`, `--affects`) append to it.
    if meta.archetype.is_some() {
        loaded.draft.archetype = meta.archetype;
    }
    if meta.template.is_some() {
        loaded.draft.template = meta.template;
    }
    if meta.review_after.is_some() {
        loaded.draft.review_after = meta.review_after;
    }
    if !meta.owners.is_empty() {
        loaded.draft.owners.extend(meta.owners);
    }
    if !meta.deciders.is_empty() {
        loaded.draft.deciders.extend(meta.deciders);
    }
    if !meta.tags.is_empty() {
        loaded.draft.tags.extend(meta.tags);
    }
    if !meta.affects.is_empty() {
        loaded.draft.affects.extend(meta.affects);
    }

    let joined = title_parts.join(" ");
    let title = if !joined.trim().is_empty() {
        joined
    } else if let Some(t) = loaded.title {
        t
    } else if let (Some("template-decision"), Some(name)) = (
        loaded.draft.archetype.as_deref(),
        loaded.draft.template.as_deref(),
    ) {
        format!("Use {name} as the ADR template")
    } else {
        return emit_lifecycle_result(
            "propose",
            ctx.json_mode,
            Err(LifecycleError::InvalidInput {
                message: "Missing ADR title for `propose`.".to_string(),
                hint: "Run `adrkeep propose \"<Title>\"` or pass `title` in `--from-json`."
                    .to_string(),
            }),
        );
    };

    let inside_git = match ensure_explicit_git_repo(ctx, opts) {
        Ok(v) => v,
        Err(err) => return emit_lifecycle_result("propose", ctx.json_mode, Err(err)),
    };

    if let Err(err) = validate_proposal(&title, &loaded.draft) {
        return emit_lifecycle_result("propose", ctx.json_mode, Err(err));
    }
    let should_branch = !opts.no_branch
        && (opts.branch || (ctx.persona == InvocationPersona::GitAdr && inside_git));
    let mut prechecked_branch = None;
    if should_branch {
        let slug = slugify(&title);
        if slug.is_empty() {
            return emit_lifecycle_result(
                "propose",
                ctx.json_mode,
                Err(LifecycleError::InvalidInput {
                    message: "ADR title must produce a non-empty kebab-case slug.".to_string(),
                    hint: "Provide an ASCII/Unicode alphanumeric title.".to_string(),
                }),
            );
        }
        let branch = format!("adr/propose-{slug}");
        let git = GitClient::new(ctx.repo_root);
        let base = git.resolve_base_branch(&ctx.cfg.base_branch, ctx.cfg.base_branch_explicit);
        if let Err(err) = git.checkout_new_branch(&branch, Some(&base)) {
            return emit_lifecycle_result("propose", ctx.json_mode, Err(LifecycleError::Git(err)));
        }
        prechecked_branch = Some(branch);
    }

    let result = propose_adr(ctx.repo_root, ctx.cfg, &title, &loaded.draft, None);
    finish_git_lifecycle(ctx, "propose", opts, prechecked_branch, result)
}

pub(crate) fn run_transition(
    ctx: CmdContext<'_>,
    target: Option<&str>,
    status: AdrStatus,
    toc: bool,
    opts: GitOpts,
) -> ExitCode {
    let cmd = if status == AdrStatus::Accepted {
        "accept"
    } else {
        "reject"
    };
    if let Err(err) = ensure_explicit_git_repo(ctx, opts) {
        return emit_lifecycle_result(cmd, ctx.json_mode, Err(err));
    }
    let result =
        transition_proposed(ctx.repo_root, ctx.cfg, target, status).and_then(|mut report| {
            if toc {
                let index = build_index_report(ctx.repo_root, ctx.cfg, false)?;
                report.affected_files.extend(index.affected_files);
                report.index_path = index.index_path;
            }
            Ok(report)
        });
    finish_git_lifecycle(ctx, cmd, opts, None, result)
}

pub(crate) fn run_deprecate(
    ctx: CmdContext<'_>,
    target: &str,
    reason: Option<&str>,
    opts: GitOpts,
) -> ExitCode {
    if let Err(err) = ensure_explicit_git_repo(ctx, opts) {
        return emit_lifecycle_result("deprecate", ctx.json_mode, Err(err));
    }
    let result = deprecate_adr(ctx.repo_root, ctx.cfg, target, reason);
    finish_git_lifecycle(ctx, "deprecate", opts, None, result)
}

pub(crate) fn run_supersede(
    ctx: CmdContext<'_>,
    old_target: &str,
    new_target: &str,
    accept_new: bool,
    opts: GitOpts,
) -> ExitCode {
    if let Err(err) = ensure_explicit_git_repo(ctx, opts) {
        return emit_lifecycle_result("supersede", ctx.json_mode, Err(err));
    }
    let result = supersede_adr(ctx.repo_root, ctx.cfg, old_target, new_target, accept_new);
    finish_git_lifecycle(ctx, "supersede", opts, None, result)
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub(crate) enum LinkRelationArg {
    Amends,
    RelatesTo,
}

pub(crate) fn run_link(
    ctx: CmdContext<'_>,
    from: &str,
    relation: LinkRelationArg,
    to: &str,
) -> ExitCode {
    let kind = match relation {
        LinkRelationArg::Amends => LinkKind::Amends,
        LinkRelationArg::RelatesTo => LinkKind::RelatesTo,
    };
    let result = link_adrs(ctx.repo_root, ctx.cfg, from, kind, to);
    emit_lifecycle_result("link", ctx.json_mode, result)
}

/// `commit` only ever stages ADR files: each path must be a plain relative path (from the
/// repository root, `./` allowed) to `records_dir` or a file or folder inside it.
fn ensure_inside_records_dir(ctx: CmdContext<'_>, path: &Path) -> Result<(), LifecycleError> {
    use std::path::Component;
    let rel = path.strip_prefix(ctx.repo_root).unwrap_or(path);
    let without_cur_dir = |p: &Path| -> Option<PathBuf> {
        p.components()
            .filter(|c| !matches!(c, Component::CurDir))
            .map(|c| match c {
                Component::Normal(part) => Some(part),
                _ => None,
            })
            .collect()
    };
    let records_dir = without_cur_dir(Path::new(&ctx.cfg.records_dir));
    let inside = match (without_cur_dir(rel), records_dir) {
        (Some(rel), Some(dir)) => rel.starts_with(&dir),
        _ => false,
    };
    if inside {
        return Ok(());
    }
    Err(LifecycleError::InvalidInput {
        message: format!(
            "refusing to commit '{}': not a path inside records_dir '{}'",
            path.display(),
            ctx.cfg.records_dir
        ),
        hint: "Pass ADR file paths relative to the repository root, e.g. docs/adr/0001-x.md."
            .to_string(),
    })
}

pub(crate) fn run_commit(
    ctx: CmdContext<'_>,
    action: &str,
    paths: &[PathBuf],
    message: Option<&str>,
) -> ExitCode {
    // `git-adr commit <file>`: the only argument is the ADR, and it names its own message.
    if paths.is_empty() && message.is_none() && ctx.repo_root.join(action).is_file() {
        let subject = match crate::commands_compat::pyadr_record(ctx, action) {
            Ok(rec) => pyadr_commit_message(ctx.cfg, &rec),
            Err(err) => return emit_lifecycle_result("commit", ctx.json_mode, Err(err)),
        };
        return run_commit(ctx, "", &[PathBuf::from(action)], Some(&subject));
    }
    if paths.is_empty() {
        return emit_lifecycle_result(
            "commit",
            ctx.json_mode,
            Err(LifecycleError::InvalidInput {
                message: "Missing file paths for `commit`.".to_string(),
                hint: "Provide one or more ADR file paths: `adrkeep commit <action> <path>...`, or `git-adr commit <path>`."
                    .to_string(),
            }),
        );
    }
    let git = GitClient::new(ctx.repo_root);
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let result = (|| -> Result<LifecycleReport, LifecycleError> {
        for path in &refs {
            ensure_inside_records_dir(ctx, path)?;
        }
        git.stage_paths(&refs)?;
        let msg = message
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("docs(adr): {action}"));
        let sha = git.commit_paths(&msg, &refs)?;
        Ok(LifecycleReport {
            action: "commit".to_string(),
            records_dir: ctx.cfg.records_dir.clone(),
            affected_files: paths.iter().map(|p| p.display().to_string()).collect(),
            removed_files: Vec::new(),
            primary_record: None,
            secondary_record: None,
            index_path: None,
            git_branch: git.current_branch().ok(),
            git_commit: Some(sha),
            output: Some(msg),
        })
    })();
    emit_lifecycle_result("commit", ctx.json_mode, result)
}

pub(crate) fn run_index(ctx: CmdContext<'_>, include_mermaid: bool) -> ExitCode {
    emit_lifecycle_result(
        "index",
        ctx.json_mode,
        build_index_report(ctx.repo_root, ctx.cfg, include_mermaid),
    )
}

pub(crate) fn run_sync(ctx: CmdContext<'_>) -> ExitCode {
    emit_lifecycle_result(
        "sync",
        ctx.json_mode,
        sync_filenames(ctx.repo_root, ctx.cfg),
    )
}

pub(crate) fn run_migrate(
    ctx: CmdContext<'_>,
    target: Option<&str>,
    all: bool,
    dry_run: bool,
) -> ExitCode {
    emit_lifecycle_result(
        "migrate",
        ctx.json_mode,
        migrate_records(ctx.repo_root, ctx.cfg, target, all, dry_run),
    )
}
