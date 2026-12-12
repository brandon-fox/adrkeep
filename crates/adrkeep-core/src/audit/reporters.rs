//! Output formatters for [`AuditReport`]: human text and GitHub Actions workflow
//! annotations (`::error` / `::warning`).

use std::fmt::Write as _;

use crate::models::{AuditFinding, AuditReport, AuditSeverity};

fn level_github(sev: AuditSeverity) -> &'static str {
    match sev {
        AuditSeverity::Error => "error",
        AuditSeverity::Warning => "warning",
        AuditSeverity::Info => "notice",
    }
}

// GitHub workflow commands require percent-encoding `%`, `\r`, and `\n` inside the message payload.
fn escape_github_msg(raw: &str) -> String {
    raw.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Formats active (non-grandfathered) findings into concise terminal-friendly lines.
pub fn render_audit_text(report: &AuditReport) -> String {
    let active: Vec<&AuditFinding> = report
        .findings
        .iter()
        .filter(|f| !f.is_grandfathered)
        .collect();
    if active.is_empty() {
        return format!(
            "OK: audited {} ADR record(s) and {} source file(s) with 0 errors and 0 warnings ({} grandfathered).",
            report.checked_records, report.scanned_source_files, report.grandfathered_count
        );
    }

    let mut out = String::new();
    for f in active {
        let sev = match f.severity {
            AuditSeverity::Error => "error",
            AuditSeverity::Warning => "warning",
            AuditSeverity::Info => "info",
        };
        let _ = writeln!(
            &mut out,
            "{sev} [{}] {}:{}: {}",
            f.rule_id, f.file_path, f.line_start, f.message
        );
    }
    let _ = write!(
        &mut out,
        "Summary: {} error(s), {} warning(s), {} grandfathered across {} ADR record(s).",
        report.error_count,
        report.warning_count,
        report.grandfathered_count,
        report.checked_records
    );
    out
}

/// Formats active findings as GitHub Actions workflow annotations (`::error` / `::warning`).
pub fn render_audit_github(report: &AuditReport) -> String {
    let mut lines = Vec::new();
    for f in &report.findings {
        if f.is_grandfathered {
            continue;
        }
        let cmd = level_github(f.severity);
        let msg = escape_github_msg(&format!("{} ({})", f.message, f.remediation_hint));
        lines.push(format!(
            "::{cmd} file={},line={},endLine={},title={}::{msg}",
            f.file_path, f.line_start, f.line_end, f.rule_id
        ));
    }
    lines.join("\n")
}
