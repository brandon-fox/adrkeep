//! Handler for the `adr context` scoped ADR and guardrail query subcommand.

use std::path::Path;
use std::process::ExitCode;

use adrkeep_core::config::ResolvedConfig;
use adrkeep_core::context::{resolve_context, ContextQuery};
use adrkeep_core::impact::{inspect_impact, ImpactReport};
use adrkeep_core::lifecycle::LifecycleError;
use adrkeep_core::lineage::{load_graph, normalize_id, LineageGraph};
use adrkeep_core::models::{CliEnvelope, ContextBundle};
use adrkeep_core::text::terminal_safe;

use crate::commands_lifecycle::{emit_diagnostics, print_json_envelope, CmdContext};

/// Executes `adr context`, rendering either a schema-validated JSON envelope or concise Markdown.
pub(crate) fn run_context(
    ctx: CmdContext<'_>,
    paths: Vec<String>,
    diff: Option<String>,
    token_budget: usize,
) -> ExitCode {
    let query = ContextQuery {
        paths,
        diff_base: diff,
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
    match build_graph(ctx, focus) {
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

fn build_graph(ctx: CmdContext<'_>, focus: Option<&str>) -> Result<LineageGraph, LifecycleError> {
    let graph = load_graph(ctx.repo_root, ctx.cfg)?;
    let Some(raw) = focus else {
        return Ok(graph);
    };
    let id = normalize_id(raw);
    if graph.node(&id).is_none() {
        return Err(LifecycleError::InvalidInput {
            message: format!("No ADR with ID '{id}'."),
            hint: "Run `adrkeep list` for the IDs in this repository.".to_string(),
        });
    }
    Ok(graph.neighbourhood(&id))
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
