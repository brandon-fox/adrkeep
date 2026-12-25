//! `ADR013`: accepted records must not change in place between a base ref and the work tree.
//!
//! Only lifecycle metadata (frontmatter, and MADR 2 `Status`/`Date`/`Supersedes` header
//! bullets, or a Nygard `Date:` line and `## Status` section) may change after acceptance; `supersede`, `deprecate` and `sync` touch nothing else. Records are matched
//! by numeric ID so `sync` renames still compare, and a Format version change (`migrate`) is
//! skipped because it rewrites the whole file by design.

use crate::git::GitClient;
use crate::lifecycle::LifecycleError;
use crate::models::{AdrStatus, AuditFinding, AuditSeverity, FormatVersion};
use crate::parser::nygard::without_lifecycle_text;
use crate::parser::{parse_adr_str, strip_bom};

use super::rules::{finding, ParsedAuditDoc};

pub(crate) fn check_accepted_edits(
    git: &GitClient,
    records_dir: &str,
    base: &str,
    docs: &[ParsedAuditDoc],
    out: &mut Vec<AuditFinding>,
) -> Result<(), LifecycleError> {
    let base_commit = git.merge_base_with_head(base)?;
    for path in git.list_files_at(&base_commit, records_dir)? {
        let name = path.rsplit('/').next().unwrap_or(&path);
        if !is_numbered_record(name) {
            continue;
        }
        // A blob that cannot be read would leave the record unchecked, so it is an error.
        let old_raw = git.show_file_at(&base_commit, &path)?;
        let Ok(old) = parse_adr_str(&old_raw, &path) else {
            continue;
        };
        let settled = matches!(
            old.frontmatter.status,
            AdrStatus::Accepted | AdrStatus::Superseded | AdrStatus::Deprecated
        );
        let Some(id) = old.numeric_id.as_deref().filter(|_| settled) else {
            continue;
        };
        let Some(cur) = docs
            .iter()
            .find(|d| d.record.numeric_id.as_deref() == Some(id))
        else {
            out.push(finding(
                "ADR013",
                AuditSeverity::Error,
                &old,
                1,
                false,
                format!(
                    "{} ADR '{id}' was deleted since {base}.",
                    capitalize(old.frontmatter.status.as_str())
                ),
                "Restore the record; retire a decision with `adrkeep deprecate` or `adrkeep supersede` instead.",
            ));
            continue;
        };
        if cur.record.format_version != old.format_version {
            continue;
        }
        let text = |raw: &str| match old.format_version {
            FormatVersion::Nygard => decision_text(&without_lifecycle_text(strip_bom(raw))),
            _ => decision_text(raw),
        };
        if text(&old_raw) != text(&cur.raw) {
            out.push(finding(
                "ADR013",
                AuditSeverity::Error,
                &cur.record,
                cur.title_line,
                false,
                format!(
                    "{} ADR '{id}' changed since {base} outside lifecycle metadata.",
                    capitalize(old.frontmatter.status.as_str())
                ),
                "Revert the edit; replace the decision with `adrkeep propose` and `adrkeep supersede` instead.",
            ));
        }
    }
    Ok(())
}

// Only numbered records can be accepted; `XXXX-` drafts and helper files are skipped.
fn is_numbered_record(name: &str) -> bool {
    let bytes = name.as_bytes();
    name.ends_with(".md")
        && bytes.len() > 5
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().collect::<String>() + chars.as_str()
    })
}

/// The record minus lifecycle metadata, with line endings and trailing blanks normalized.
pub(crate) fn decision_text(raw: &str) -> String {
    let raw = strip_bom(raw);
    let body = strip_frontmatter(raw);
    // MADR 2 metadata bullets sit in the header, before the first `##` section; bullets in
    // the sections (or in code) are decision content.
    let mut in_header = true;
    let lines: Vec<&str> = body
        .lines()
        .map(str::trim_end)
        .filter(|l| {
            if l.starts_with("## ") || l.trim_start().starts_with("```") {
                in_header = false;
            }
            !(in_header && is_metadata_bullet(l))
        })
        .collect();
    lines.join("\n").trim().to_string()
}

fn strip_frontmatter(raw: &str) -> &str {
    let Some(rest) = raw
        .strip_prefix("---\n")
        .or_else(|| raw.strip_prefix("---\r\n"))
    else {
        return raw;
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        offset += line.len();
        if line.trim_end() == "---" {
            return &rest[offset..];
        }
    }
    raw
}

// MADR 2 keeps lifecycle metadata in body bullets such as `* Status: superseded by ...`.
fn is_metadata_bullet(line: &str) -> bool {
    let t = line.trim_start();
    let Some(rest) = t.strip_prefix('*').or_else(|| t.strip_prefix('-')) else {
        return false;
    };
    let key = rest
        .trim_start()
        .trim_start_matches('*')
        .to_ascii_lowercase();
    ["status", "date", "supersedes", "superseded"]
        .iter()
        .any(|k| key.starts_with(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_supersedes_is_metadata_but_section_bullets_are_decision() {
        let v1 = "# T\n\n* Status: accepted\n* Date: 2020-01-01\n\n## Decision Outcome\n\n- Status quo is required\n";
        let v1_linked = "# T\n\n* Status: accepted\n* Supersedes: ADR-0001\n* Date: 2020-02-01\n\n## Decision Outcome\n\n- Status quo is required\n";
        let v1_edited = "# T\n\n* Status: accepted\n* Date: 2020-01-01\n\n## Decision Outcome\n\n- Status quo is optional\n";
        assert_eq!(decision_text(v1), decision_text(v1_linked));
        assert_ne!(decision_text(v1), decision_text(v1_edited));
    }

    #[test]
    fn metadata_changes_are_ignored_and_body_changes_are_not() {
        let v2 = "---\nstatus: accepted\ndate: 2026-01-01\n---\n\n# T\n\n## Decision\n\nD.\n";
        let superseded =
            "---\nstatus: superseded\ndate: 2026-02-01\nsuperseded_by: '0002'\n---\n\n# T\n\n## Decision\n\nD.\n\n";
        let edited = "---\nstatus: accepted\ndate: 2026-01-01\n---\n\n# T\n\n## Decision\n\nE.\n";
        assert_eq!(decision_text(v2), decision_text(superseded));
        assert_ne!(decision_text(v2), decision_text(edited));

        let v1 = "# T\n\n* Status: accepted\n* Date: 2020-01-01\n\n## Decision Outcome\n\nD.\n";
        let v1_sup =
            "# T\r\n\r\n* **Status:** superseded by [ADR-0002](0002-x.md)\r\n* Date: 2020-03-01\r\n\r\n## Decision Outcome\r\n\r\nD.\r\n";
        assert_eq!(decision_text(v1), decision_text(v1_sup));
    }
}
