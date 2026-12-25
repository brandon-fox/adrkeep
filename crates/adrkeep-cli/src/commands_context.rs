//! Handler for the `adr context` scoped ADR and guardrail query subcommand.

use std::io::Read as _;
use std::path::Path;
use std::process::ExitCode;

use adrkeep_core::config::ResolvedConfig;
use adrkeep_core::context::{resolve_context, ContextQuery};
use adrkeep_core::impact::{inspect_impact, ImpactReport};
use adrkeep_core::lifecycle::LifecycleError;
use adrkeep_core::lineage::load_graph_around;
use adrkeep_core::models::{CliEnvelope, ContextBundle};
use adrkeep_core::text::terminal_safe;

use crate::commands_lifecycle::{emit_diagnostics, print_json_envelope, CmdContext};

/// Small, because an agent may edit many files in one session.
const HOOK_TOKEN_BUDGET: usize = 600;

/// Executes `adr context`, rendering either a schema-validated JSON envelope or concise Markdown.
pub(crate) fn run_context(
    ctx: CmdContext<'_>,
    paths: Vec<String>,
    diff: Option<String>,
    as_of: Option<String>,
    token_budget: usize,
) -> ExitCode {
    let query = ContextQuery {
        paths,
        diff_base: diff,
        as_of,
        token_budget,
    };
    match resolve_context(ctx.repo_root, ctx.cfg, &query) {
        Ok(bundle) => {
            if ctx.json_mode {
                print_json_envelope(&CliEnvelope::success("context", bundle));
            } else {
                print_context_markdown(&bundle);
            }
            ExitCode::SUCCESS
        }
        Err(err) => emit_diagnostics(
            "context",
            err.exit_code(),
            ctx.json_mode,
            vec![err.to_diagnostic()],
        ),
    }
}

/// Answers a Claude Code `PreToolUse` event for `Edit` or `Write`: the governing decisions become
/// context for the agent, and the edit itself is neither allowed nor refused. Always succeeds
/// when called as documented, because exit code `2` would block the edit; without a matching decision it says nothing.
pub(crate) fn run_context_hook(ctx: CmdContext<'_>) -> ExitCode {
    if ctx.json_mode {
        let refused = LifecycleError::InvalidInput {
            message: "--hook cannot be used with --json.".to_string(),
            hint: "Drop `--json`: the hook answers in the format Claude Code expects.".to_string(),
        };
        return emit_diagnostics("context", 2, true, vec![refused.to_diagnostic()]);
    }
    let mut event = String::new();
    let answer = std::io::stdin()
        .read_to_string(&mut event)
        .ok()
        .and_then(|_| hook_answer(ctx, &event));
    if let Some(answer) = answer {
        println!("{answer}");
    }
    ExitCode::SUCCESS
}

fn hook_answer(ctx: CmdContext<'_>, event: &str) -> Option<serde_json::Value> {
    let event: serde_json::Value = serde_json::from_str(event).ok()?;
    let file = Path::new(event["tool_input"]["file_path"].as_str()?);
    // A file that is about to be created cannot be canonicalized, but its folder may be a link.
    let canonical = file
        .ancestors()
        .find_map(|dir| Some((dir, dir.canonicalize().ok()?)))
        .map(|(dir, real)| real.join(file.strip_prefix(dir).unwrap_or(file)))?;
    let path = canonical
        .strip_prefix(ctx.repo_root.canonicalize().ok()?)
        .ok()?;
    let path = path.to_str()?.replace('\\', "/");
    let query = ContextQuery {
        paths: vec![path.clone()],
        token_budget: HOOK_TOKEN_BUDGET,
        ..ContextQuery::default()
    };
    let bundle = resolve_context(ctx.repo_root, ctx.cfg, &query).ok()?;
    if bundle.active_decisions.is_empty() && bundle.do_not_follow.is_empty() {
        return None;
    }
    Some(serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "additionalContext": terminal_safe(&render_context_markdown(&bundle)),
        }
    }))
}

/// Prints active decisions and `do_not_follow` guardrails in human- and agent-readable Markdown,
/// with control characters from ADR text escaped.
fn print_context_markdown(bundle: &ContextBundle) {
    print!("{}", terminal_safe(&render_context_markdown(bundle)));
}

fn render_context_markdown(bundle: &ContextBundle) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let trunc_label = if bundle.truncated { " [truncated]" } else { "" };
    let _ = writeln!(
        out,
        "# ADR Context (~{}/{} tokens){}",
        bundle.token_estimate, bundle.token_budget, trunc_label
    );
    if !bundle.queried_paths.is_empty() {
        let _ = writeln!(out, "\nQueried paths: {}", bundle.queried_paths.join(", "));
    }
    if let Some(ref base) = bundle.diff_base {
        let _ = writeln!(out, "Diff base: {base}");
    }
    if let Some(ref commit) = bundle.as_of_commit {
        let _ = writeln!(out, "Decisions as of commit: {commit}");
    }

    let _ = writeln!(
        out,
        "\n## Active Decisions ({})",
        bundle.active_decisions.len()
    );
    if bundle.active_decisions.is_empty() {
        let _ = writeln!(out, "- _None matched._");
    } else {
        for dec in &bundle.active_decisions {
            let _ = writeln!(
                out,
                "- **{}** ({}) — {} [{}]",
                dec.id, dec.title, dec.decision_summary, dec.path
            );
            if !dec.supersedes.is_empty() {
                let _ = writeln!(out, "  - Replaces {}", dec.supersedes.join(", "));
            }
            if !dec.amended_by.is_empty() {
                let _ = writeln!(out, "  - Amended by {}", dec.amended_by.join(", "));
            }
            for c in &dec.key_consequences {
                let _ = writeln!(out, "  - {c}");
            }
        }
    }

    if !bundle.do_not_follow.is_empty() {
        let _ = writeln!(
            out,
            "\n## Do Not Follow Guardrails ({})",
            bundle.do_not_follow.len()
        );
        for notice in &bundle.do_not_follow {
            let _ = writeln!(
                out,
                "- **{}** [{}]: {} ({}) [{}]",
                notice.id,
                notice.status.as_str(),
                notice.notice,
                notice.title,
                notice.path
            );
        }
    }
    out
}

/// Executes `adrkeep graph [ID]`: the full lineage graph, or one decision's neighbourhood,
/// as a JSON envelope (`graph.schema.json`) or Mermaid text.
pub(crate) fn run_graph(ctx: CmdContext<'_>, focus: Option<&str>) -> ExitCode {
    match load_graph_around(ctx.repo_root, ctx.cfg, focus) {
        Ok(graph) => {
            if ctx.json_mode {
                print_json_envelope(&CliEnvelope::success("graph", graph));
            } else {
                print!("{}", terminal_safe(&graph.to_mermaid()));
            }
            ExitCode::SUCCESS
        }
        Err(err) => emit_diagnostics(
            "graph",
            err.exit_code(),
            ctx.json_mode,
            vec![err.to_diagnostic()],
        ),
    }
}

/// Executes `adrkeep inspect <target> --impact` for an already resolved record path.
pub(crate) fn run_impact(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    record_path: &Path,
    json_mode: bool,
) -> ExitCode {
    match inspect_impact(repo_root, cfg, record_path) {
        Ok(report) => {
            if json_mode {
                print_json_envelope(&CliEnvelope::success("inspect", report));
            } else {
                print!("{}", terminal_safe(&render_impact(&report)));
            }
            ExitCode::SUCCESS
        }
        Err(err) => emit_diagnostics(
            "inspect",
            err.exit_code(),
            json_mode,
            vec![err.to_diagnostic()],
        ),
    }
}

fn render_impact(report: &ImpactReport) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{} | {} | {}",
        report.id,
        report.status.as_str(),
        report.title
    );
    if let Some(ref gov) = report.governed_by {
        let _ = writeln!(
            out,
            "Governed now by {} ({}): {} [{}]",
            gov.id,
            gov.status.as_str(),
            gov.title,
            gov.path
        );
    }
    for g in &report.globs {
        let _ = writeln!(out, "affects {} -> {} file(s)", g.glob, g.matched_files);
        for f in &g.files {
            let _ = writeln!(out, "  {f}");
        }
        if g.matched_files > g.files.len() {
            let _ = writeln!(out, "  ... {} more", g.matched_files - g.files.len());
        }
    }
    for c in &report.citations {
        let _ = writeln!(out, "cited by {}:{}", c.path, c.line);
    }
    for path in &report.unreadable {
        let _ = writeln!(out, "not scanned (unreadable): {path}");
    }
    if report.globs.is_empty() && report.citations.is_empty() {
        out.push_str("No affects globs and no citing source comments.\n");
    }
    out
}
