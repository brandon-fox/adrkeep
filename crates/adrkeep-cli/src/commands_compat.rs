//! `pyadr` 0.19.0 and `git-adr` behavior that differs from the native commands: helper
//! subcommands, `config` on the legacy `.adr` file, commit message wording, and `init` options.
//!
//! Output that scripts capture (helpers, `config KEY`) matches pyadr byte for byte; the
//! recorded sessions in `tests/fixtures/pyadr-golden/` hold what pyadr does.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use adrkeep_core::config::ResolvedConfig;
use adrkeep_core::git::GitClient;
use adrkeep_core::lifecycle::{sync_filenames_for, LifecycleError};
use adrkeep_core::models::{AdrRecord, AdrStatus, CliEnvelope, InvocationPersona, LifecycleReport};
use adrkeep_core::parser::{parse_adr_file, resolve_adr_target};
use adrkeep_core::slug::{slug_matches_title, slugify, title_slug};
use adrkeep_core::text::terminal_safe;
use clap::Args;

use crate::commands_lifecycle::{
    emit_config_error, emit_lifecycle_result, finish_git_lifecycle, print_json_envelope,
    CmdContext, GitOpts,
};
use crate::{emit_config_get, emit_config_usage, print_config_summary};

/// The branch `git-adr init` creates in a repository that already has commits.
const INIT_BRANCH: &str = "adr-init-repo";

#[derive(Debug, Clone, Copy, Default, Args)]
pub(crate) struct LegacyInitArgs {
    /// Erase the records directory and everything in it first (pyadr and git-adr only)
    #[arg(long, short = 'f')]
    pub(crate) force: bool,
    /// Record that the repository holds only ADRs, so commit messages start with `feat(adr):`
    /// (git-adr only)
    #[arg(long, short = 'a')]
    pub(crate) adr_only_repo: bool,
}

/// Checks the pyadr-only `init` options and applies `--force`.
pub(crate) fn prepare_legacy_init(
    ctx: CmdContext<'_>,
    legacy: LegacyInitArgs,
) -> Result<(), LifecycleError> {
    let refuse = |message: &str, hint: &str| {
        Err(LifecycleError::InvalidInput {
            message: message.to_string(),
            hint: hint.to_string(),
        })
    };
    if legacy.force && ctx.persona == InvocationPersona::Adrkeep {
        return refuse(
            "`init --force` erases existing records and is only for `pyadr` and `git-adr`",
            "Run `adrkeep init` without --force; it keeps existing records.",
        );
    }
    if legacy.adr_only_repo && ctx.persona != InvocationPersona::GitAdr {
        return refuse(
            "`init --adr-only-repo` sets git-adr commit messages",
            "Run it as `git-adr init --adr-only-repo`.",
        );
    }
    if ctx.persona == InvocationPersona::GitAdr {
        // Checked before anything is erased or written, so a refusal leaves nothing half done.
        let git = GitClient::new(ctx.repo_root);
        let will_commit =
            legacy.force || !has_first_record(&ctx.repo_root.join(&ctx.cfg.records_dir));
        if will_commit && git.has_commits() && git.rev_exists(&format!("refs/heads/{INIT_BRANCH}"))
        {
            return refuse(
                "branch `adr-init-repo` already exists, and `git-adr init` commits to a new one",
                "Delete or rename the branch, then run the command again.",
            );
        }
    }
    if !legacy.force {
        return Ok(());
    }
    let dir = ctx.repo_root.join(&ctx.cfg.records_dir);
    let io_error = |source| LifecycleError::Io {
        path: dir.display().to_string(),
        source,
    };
    if !dir.exists() {
        return Ok(());
    }
    // `records_dir` is already known to stay inside the repository; it may still be the
    // repository itself, or hold it through a symlink, and that must never be erased.
    let target = dir.canonicalize().map_err(io_error)?;
    let root = ctx.repo_root.canonicalize().map_err(io_error)?;
    if root.starts_with(&target) || target.join(".git").exists() {
        return refuse(
            "refusing to erase records_dir: it is the repository root",
            "Set records_dir to a directory that holds only ADRs.",
        );
    }
    if target != root.join(&ctx.cfg.records_dir) {
        return refuse(
            "refusing to erase records_dir: it is reached through a symbolic link",
            "Set records_dir to the real directory.",
        );
    }
    fs::remove_dir_all(&target).map_err(io_error)
}

fn has_first_record(records_dir: &Path) -> bool {
    fs::read_dir(records_dir).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().starts_with("0000-"))
    })
}

/// Commits what `git-adr init` wrote: on the current branch of an empty repository, else on a new
/// `adr-init-repo` branch. Nothing is committed when the repository already had its first record.
pub(crate) fn commit_new_repository(
    git: &GitClient,
    cfg: &ResolvedConfig,
    report: &mut LifecycleReport,
    erased: bool,
) -> Result<(), LifecycleError> {
    if report.primary_record.is_none() {
        return Ok(());
    }
    if git.has_commits() {
        git.checkout_new_branch(INIT_BRANCH, None)?;
        report.git_branch = Some(INIT_BRANCH.to_string());
    }
    let mut paths: Vec<&Path> = report.affected_files.iter().map(Path::new).collect();
    if cfg.adr_only_repo {
        paths.push(Path::new(".adr"));
    }
    if erased {
        // The whole directory, so records that `--force` erased are committed as deletions.
        paths.push(Path::new(&cfg.records_dir));
    }
    git.stage_paths(&paths)?;
    let message = format!("{} initialise adr repository", commit_prefix(cfg));
    report.git_commit = Some(git.commit_paths(&message, &paths)?);
    Ok(())
}

/// `pyadr config` and `git-adr config`: `--list`, `--unset KEY`, `KEY`, or `KEY VALUE`, all on
/// the legacy `.adr` file.
pub(crate) fn run_legacy_config(
    ctx: CmdContext<'_>,
    records_dir_cli: Option<&str>,
    args: &[String],
    list: bool,
    unset: bool,
) -> ExitCode {
    let CmdContext { cfg, json_mode, .. } = ctx;
    let updated = match (args, list, unset) {
        (_, true, _) if json_mode => return print_config_summary(cfg, true),
        (_, true, _) => {
            if ctx.persona == InvocationPersona::GitAdr {
                println!("adr-only-repo = {}", cfg.adr_only_repo);
            }
            println!("records-dir = {}", terminal_safe(&cfg.records_dir));
            return ExitCode::SUCCESS;
        }
        ([key], _, true) => ResolvedConfig::unset_legacy_config_value(ctx.repo_root, key),
        ([key], _, false) if json_mode => return emit_config_get(cfg, key, true),
        ([key], _, false) => match cfg.get_value(key) {
            Ok(value) => {
                let value = value.unwrap_or_default();
                println!("{} = {}", terminal_safe(key), terminal_safe(&value));
                return ExitCode::SUCCESS;
            }
            Err(err) => Err(err),
        },
        ([key, value], _, false) => {
            ResolvedConfig::set_config_value(ctx.repo_root, key, value, true)
        }
        _ => {
            return emit_config_usage(
                &format!("Unexpected config arguments: '{}'.", args.join(" ")),
                json_mode,
            )
        }
    };
    let result = updated.and_then(|mut cfg| {
        cfg.apply_cli_overrides(records_dir_cli)?;
        Ok(cfg)
    });
    match result {
        Ok(cfg) => print_config_summary(&cfg, json_mode),
        Err(err) => emit_config_error("config", json_mode, &err),
    }
}

fn commit_prefix(cfg: &ResolvedConfig) -> &'static str {
    if cfg.adr_only_repo {
        "feat(adr):"
    } else {
        "docs(adr):"
    }
}

/// The commit message git-adr gives an ADR, such as `docs(adr): [accepted] 0002-use-valkey`.
pub(crate) fn pyadr_commit_message(cfg: &ResolvedConfig, rec: &AdrRecord) -> String {
    let status = rec.frontmatter.status;
    let prefix = if status == AdrStatus::Proposed {
        "chore(adr):"
    } else {
        commit_prefix(cfg)
    };
    let stem = Path::new(&rec.file_path)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    format!("{prefix} [{}] {stem}", status.as_str())
}

/// Reads the ADR a helper was pointed at, refusing one whose filename and title disagree.
pub(crate) fn pyadr_record(ctx: CmdContext<'_>, target: &str) -> Result<AdrRecord, LifecycleError> {
    let rec = read_record(ctx, target)?;
    if slug_matches_title(&rec.slug, &rec.title) {
        return Ok(rec);
    }
    Err(LifecycleError::InvalidInput {
        message: format!(
            "'{}' does not have the correct title slug ('{}')",
            rec.file_path,
            title_slug(&rec.title)
        ),
        hint: "Run `git-adr helper sync-filename <file>` first.".to_string(),
    })
}

fn read_record(ctx: CmdContext<'_>, target: &str) -> Result<AdrRecord, LifecycleError> {
    let records_dir = ctx.repo_root.join(&ctx.cfg.records_dir);
    let path = resolve_adr_target(ctx.repo_root, &records_dir, target)?;
    Ok(parse_adr_file(ctx.repo_root, &path)?)
}

fn branch_title(rec: &AdrRecord) -> Result<String, LifecycleError> {
    let request = match rec.frontmatter.status {
        AdrStatus::Proposed => "propose",
        AdrStatus::Deprecated => "deprecate",
        AdrStatus::Superseded => "supersede",
        status => {
            return Err(LifecycleError::InvalidStateTransition {
                id_or_path: rec.file_path.clone(),
                current_status: status.as_str().to_string(),
                attempted_action: "name a review branch for".to_string(),
                hint: "Only proposed, deprecated and superseded ADRs have review branches."
                    .to_string(),
            })
        }
    };
    Ok(format!("{request}-{}", rec.slug))
}

const HELPER_HINT: &str = "Use one of: slug, lowercase, sync-filename, commit-message, \
branch-title (each takes an ADR file), title-slug, title-lowercase (each takes title text).";

pub(crate) fn run_helper(ctx: CmdContext<'_>, args: &[String]) -> ExitCode {
    let fail = |message: String| {
        emit_lifecycle_result(
            "helper",
            ctx.json_mode,
            Err(LifecycleError::InvalidInput {
                message,
                hint: HELPER_HINT.to_string(),
            }),
        )
    };
    let Some((sub, rest)) = args.split_first() else {
        return fail("Missing helper subcommand.".to_string());
    };

    if sub == "sync-filename" {
        let target = rest.first().map(String::as_str);
        let res = sync_filenames_for(ctx.repo_root, ctx.cfg, target);
        let opts = GitOpts {
            branch: false,
            no_branch: true,
            stage: false,
            no_stage: false,
            commit: false,
        };
        return finish_git_lifecycle(ctx, "helper", opts, None, res);
    }

    let text = rest.join(" ");
    let out = match (sub.as_str(), rest) {
        ("title-slug", _) => Ok(slugify(&text)),
        ("title-lowercase", _) => Ok(text.trim().to_lowercase()),
        ("slug", [file]) => read_record(ctx, file).map(|rec| title_slug(&rec.title)),
        ("lowercase", [file]) => read_record(ctx, file).map(|rec| rec.title.to_lowercase()),
        ("commit-message", [file]) => {
            pyadr_record(ctx, file).map(|rec| pyadr_commit_message(ctx.cfg, &rec))
        }
        ("branch-title", [file]) => pyadr_record(ctx, file).and_then(|rec| branch_title(&rec)),
        ("slug" | "lowercase" | "commit-message" | "branch-title", _) => {
            return fail(format!("`helper {sub}` takes one ADR file."));
        }
        (other, _) => return fail(format!("Unknown helper subcommand '{other}'.")),
    };

    match out {
        Ok(out) if !ctx.json_mode => {
            println!("{}", terminal_safe(&out));
            ExitCode::SUCCESS
        }
        Ok(out) => {
            print_json_envelope(&CliEnvelope::success(
                "helper",
                LifecycleReport {
                    action: "helper".to_string(),
                    records_dir: ctx.cfg.records_dir.clone(),
                    affected_files: Vec::new(),
                    removed_files: Vec::new(),
                    primary_record: None,
                    secondary_record: None,
                    index_path: None,
                    git_branch: None,
                    git_commit: None,
                    output: Some(out),
                },
            ));
            ExitCode::SUCCESS
        }
        Err(err) => emit_lifecycle_result("helper", ctx.json_mode, Err(err)),
    }
}
