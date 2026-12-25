//! Output formatters for [`AuditReport`]: human text, GitHub Actions workflow
//! annotations (`::error` / `::warning`), and SARIF v2.1.0 JSON documents.

use std::fmt::Write as _;

use serde_json::{json, Value};

use crate::models::{builtin_rule_catalog, AuditFinding, AuditReport, AuditSeverity};
use crate::text::{single_line, terminal_safe};

fn level_sarif(sev: AuditSeverity) -> &'static str {
    match sev {
        AuditSeverity::Error => "error",
        AuditSeverity::Warning => "warning",
        AuditSeverity::Info => "note",
    }
}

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
    let mut out = render_findings_text(report);
    if let Some(count) = report.unchanged_count.filter(|count| *count > 0) {
        let _ = write!(
            &mut out,
            "\n{count} finding(s) in files unchanged since the base ref are not shown."
        );
    }
    out
}

fn render_findings_text(report: &AuditReport) -> String {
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

/// Serializes active findings into a SARIF v2.1.0 report for GitHub Code Scanning.
pub fn render_audit_sarif(report: &AuditReport) -> Value {
    let rules: Vec<Value> = builtin_rule_catalog()
        .into_iter()
        .map(|r| {
            json!({
                "id": r.rule_id,
                "name": r.name,
                "shortDescription": { "text": r.name },
                "fullDescription": { "text": r.description },
                "defaultConfiguration": {
                    "level": level_sarif(r.default_severity)
                }
            })
        })
        .collect();

    let results: Vec<Value> = report
        .findings
        .iter()
        .filter(|f| !f.is_grandfathered)
        .map(|f| {
            json!({
                "ruleId": f.rule_id,
                "level": level_sarif(f.severity),
                "message": {
                    "text": format!("{} Hint: {}", f.message, f.remediation_hint)
                },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": { "uri": f.file_path },
                        "region": {
                            "startLine": f.line_start.max(1),
                            "endLine": f.line_end.max(1)
                        }
                    }
                }]
            })
        })
        .collect();

    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "adrkeep",
                    "version": env!("CARGO_PKG_VERSION"),
                    "rules": rules
                }
            },
            "results": results
        }]
    })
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
            unchanged_count: None,
            fixed_files: Vec::new(),
            template_decision: None,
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
