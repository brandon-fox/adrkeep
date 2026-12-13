//! Output formatters for [`AuditReport`]: human text and GitHub Actions workflow
//! annotations (`::error` / `::warning`).

use std::fmt::Write as _;

use crate::models::{AuditFinding, AuditReport, AuditSeverity};
use crate::text::{single_line, terminal_safe};

fn level_github(sev: AuditSeverity) -> &'static str {
    match sev {
        AuditSeverity::Error => "error",
        AuditSeverity::Warning => "warning",
        AuditSeverity::Info => "notice",
    }
}

// GitHub workflow commands require percent-encoding `%`, `\r`, and `\n` inside the message payload.
fn escape_github_msg(raw: &str) -> String {
    terminal_safe(raw)
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Escapes a workflow-command property value (`file=`), which also may not contain `:` or `,`.
fn escape_github_property(raw: &str) -> String {
    escape_github_msg(raw)
        .replace(':', "%3A")
        .replace(',', "%2C")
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
            f.rule_id,
            single_line(&f.file_path),
            f.line_start,
            single_line(&f.message)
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
            escape_github_property(&f.file_path),
            f.line_start,
            f.line_end,
            f.rule_id
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AuditMode;

    fn report_with(file_path: &str, message: &str) -> AuditReport {
        AuditReport {
            findings: vec![AuditFinding {
                rule_id: "ADR003".to_string(),
                severity: AuditSeverity::Error,
                file_path: file_path.to_string(),
                adr_id: None,
                line_start: 1,
                line_end: 1,
                is_grandfathered: false,
                message: message.to_string(),
                remediation_hint: "fix".to_string(),
            }],
            mode: AuditMode::Full,
            records_dir: "docs/adr".to_string(),
            checked_records: 1,
            scanned_source_files: 0,
            error_count: 1,
            warning_count: 0,
            grandfathered_count: 0,
            fixed_files: Vec::new(),
        }
    }

    #[test]
    fn text_findings_cannot_forge_lines_or_escapes() {
        let out = render_audit_text(&report_with(
            "docs/adr/a.md\nerror [ADR001] fake.md:1: forged",
            "bad \u{1b}[31mred",
        ));
        assert_eq!(out.lines().count(), 2, "{out}");
        assert!(!out.contains('\u{1b}'), "{out}");
    }

    #[test]
    fn github_annotations_escape_controls_and_property_delimiters() {
        let out = render_audit_github(&report_with("docs/adr/a,b:c.md", "x \u{1b}[31m\ny"));
        assert!(out.contains("file=docs/adr/a%2Cb%3Ac.md,"), "{out}");
        assert!(!out.contains('\u{1b}') && !out.contains('\n'), "{out}");
    }
}
