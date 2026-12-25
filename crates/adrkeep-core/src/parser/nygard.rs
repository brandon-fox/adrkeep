//! Read-only parser for Nygard records, the format `adr-tools` writes: `# 1. Title`, a `Date:`
//! line, and a `## Status` section that also holds the links to other records.

use std::path::Path;

use crate::models::{AdrFrontmatter, AdrLink, AdrRecord, AdrStatus, FormatVersion, LinkRelation};
use crate::slug::strip_title_number_prefix;

use super::lines::{is_valid_iso_date, parse_filename_identity, sha256_hex};
use super::madr_v1::extract_all_four_digit_ids;
use super::markdown::ParsedMarkdown;
use super::ParseError;

/// Nygard sections are what the `default` archetype asks for.
const ARCHETYPE: &str = "default";

struct StatusSection {
    status: AdrStatus,
    deprecation_reason: Option<String>,
    links: Vec<AdrLink>,
}

/// Returns `true` when the document keeps its status in a `## Status` section.
pub(super) fn has_status_section(md: &ParsedMarkdown) -> bool {
    status_bounds(md).is_some()
}

fn status_bounds(md: &ParsedMarkdown) -> Option<(usize, usize)> {
    md.sections
        .iter()
        .find(|s| s.heading_level == 2 && s.heading_text.eq_ignore_ascii_case("status"))
        .map(|s| (s.line_start, s.line_end))
}

/// The record without its `Date:` line and `## Status` section, which change over its life.
pub(crate) fn without_lifecycle_text(raw: &str) -> String {
    let Ok(md) = super::markdown::parse_markdown_body(raw, "", 0) else {
        return raw.to_string();
    };
    let (start, end) = status_bounds(&md).unwrap_or((usize::MAX, 0));
    let date = date_line(raw, &md).map(|(line, _)| line);
    let kept: Vec<&str> = raw
        .lines()
        .enumerate()
        .filter(|(idx, _)| {
            let line = idx + 1;
            !(start..=end).contains(&line) && Some(line) != date
        })
        .map(|(_, text)| text)
        .collect();
    kept.join("\n")
}

fn date_line(raw: &str, md: &ParsedMarkdown) -> Option<(usize, String)> {
    let first_section = md.sections.first().map_or(usize::MAX, |s| s.line_start);
    raw.lines()
        .enumerate()
        .map(|(idx, line)| (idx + 1, line))
        .take_while(|(line, _)| *line < first_section)
        .find_map(|(line, text)| {
            let (key, value) = text.split_once(':')?;
            let is_date = key.trim().trim_matches('*').eq_ignore_ascii_case("date");
            is_date.then(|| (line, value.trim_matches(['*', ' ', '\t']).to_string()))
        })
}

/// The IDs a link line points to: link targets (`(0004-x.md)`) first, because a linked title may
/// hold a year, then bare 4-digit IDs, then a short number such as `ADR 4`.
fn linked_ids(text: &str) -> Vec<String> {
    let from_files: Vec<String> = text
        .split("](")
        .skip(1)
        .filter_map(|rest| rest.split([')', '#', ' ']).next())
        .filter_map(|target| parse_filename_identity(Path::new(target)).0)
        .collect();
    if !from_files.is_empty() {
        return from_files;
    }
    let ids = extract_all_four_digit_ids(text);
    if !ids.is_empty() {
        return ids;
    }
    text.split(|c: char| !c.is_ascii_digit())
        .find(|digits| (1..4).contains(&digits.len()))
        .map(|digits| vec![format!("{digits:0>4}")])
        .unwrap_or_default()
}

fn relation_of(line: &str) -> Option<LinkRelation> {
    let lower = line.to_ascii_lowercase();
    // `adr-tools` itself writes the "c" spelling.
    let has = |s_form: &str, c_form: &str| lower.starts_with(s_form) || lower.starts_with(c_form);
    if has("superseded by", "superceded by") {
        Some(LinkRelation::SupersededBy)
    } else if has("supersedes", "supercedes") {
        Some(LinkRelation::Supersedes)
    } else if lower.starts_with("amends") {
        // The `Amended by` line on the other record says the same thing.
        Some(LinkRelation::Amends)
    } else {
        None
    }
}

fn parse_status_section(
    raw: &str,
    (start, end): (usize, usize),
    file_path: &str,
) -> Result<StatusSection, ParseError> {
    let mut status = None;
    let mut deprecation_reason = None;
    let mut links = Vec::new();
    for (idx, line) in raw.lines().enumerate().take(end).skip(start) {
        let text = line.trim().trim_start_matches(['*', '-', '_', ' ']);
        let relation = relation_of(text);
        if let Some(relation_type) = relation {
            links.extend(linked_ids(text).into_iter().map(|id| AdrLink {
                target_numeric_id: id,
                relation_type,
                is_reciprocal: relation_type == LinkRelation::Supersedes,
                line_number: idx + 1,
            }));
        }
        let (word, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let Some(found) = AdrStatus::parse_token(word) else {
            continue;
        };
        if found == AdrStatus::Deprecated && !rest.trim().is_empty() {
            deprecation_reason = Some(rest.trim().to_string());
        }
        // Later lines add to the first status, except that a superseded record stays superseded.
        if status.is_none() || found == AdrStatus::Superseded {
            status = Some(found);
        }
    }
    let status = status.ok_or_else(|| {
        ParseError::adr003(
            file_path,
            start,
            "The '## Status' section names no known status.",
            "Use one of: Proposed, Accepted, Rejected, Deprecated, Superseded by [N. Title](file).",
        )
    })?;
    Ok(StatusSection {
        status,
        deprecation_reason,
        links,
    })
}

/// Builds the record for a document that [`has_status_section`].
pub(super) fn parse_nygard_record(
    raw: &str,
    md: ParsedMarkdown,
    file_path: &str,
) -> Result<AdrRecord, ParseError> {
    let bounds = status_bounds(&md).unwrap_or((1, 1));
    let section = parse_status_section(raw, bounds, file_path)?;
    let (date_at, date) = date_line(raw, &md).unwrap_or((md.title_line, String::new()));
    if !is_valid_iso_date(&date) {
        return Err(ParseError::adr003(
            file_path,
            date_at,
            format!("Missing or invalid 'Date:' line ('{date}')."),
            "Add 'Date: YYYY-MM-DD' below '# <Title>'.",
        ));
    }
    let targets = |relation| {
        section
            .links
            .iter()
            .filter(move |l| l.relation_type == relation)
            .map(|l| l.target_numeric_id.clone())
    };
    let amends = targets(LinkRelation::Amends).collect();
    let supersedes = targets(LinkRelation::Supersedes).collect();
    let superseded_by = targets(LinkRelation::SupersededBy).next();
    let (numeric_id, is_draft_xxxx, slug) = parse_filename_identity(Path::new(file_path));
    Ok(AdrRecord {
        adr_uid: file_path.to_string(),
        numeric_id,
        is_draft_xxxx,
        slug,
        file_path: file_path.to_string(),
        format_version: FormatVersion::Nygard,
        title: strip_title_number_prefix(&md.title).to_string(),
        frontmatter: AdrFrontmatter {
            status: section.status,
            date,
            archetype: ARCHETYPE.to_string(),
            owners: Vec::new(),
            deciders: Vec::new(),
            tags: Vec::new(),
            affects: Vec::new(),
            review_after: None,
            supersedes,
            superseded_by,
            relates_to: Vec::new(),
            amends,
            deprecation_reason: section.deprecation_reason,
            decides: None,
            template: None,
        },
        sections: md.sections,
        links: section.links,
        content_sha256: sha256_hex(raw),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_adr_str;

    fn doc(status: &str) -> String {
        format!("# 3. Use Kafka\n\nDate: 2020-01-02\n\n## Status\n\n{status}\n\n## Context\n\nC.\n")
    }

    #[test]
    fn reads_what_adr_tools_writes() {
        let raw = doc("Accepted\n\nSupercedes [2. Use 2019 queue](0002-use-2019-queue.md)");
        let rec = parse_adr_str(&raw, "doc/adr/0003-use-kafka.md").expect("nygard");
        assert_eq!(rec.format_version, FormatVersion::Nygard);
        assert_eq!(rec.title, "Use Kafka");
        assert_eq!(rec.frontmatter.status, AdrStatus::Accepted);
        assert_eq!(rec.frontmatter.date, "2020-01-02");
        assert_eq!(rec.frontmatter.supersedes, ["0002"]);
        assert_eq!(rec.links[0].line_number, 9);
    }

    #[test]
    fn superseded_and_deprecated_forms() {
        for line in [
            "Superceded by [12. X](0012-x.md)",
            "Accepted\n\nSuperseded by ADR-0012",
            "Superseded by ADR 12",
        ] {
            let rec = parse_adr_str(&doc(line), "doc/adr/0003-x.md").expect(line);
            assert_eq!(rec.frontmatter.status, AdrStatus::Superseded, "{line}");
            assert_eq!(rec.frontmatter.superseded_by.as_deref(), Some("0012"));
        }
        let rec = parse_adr_str(&doc("Deprecated too slow"), "doc/adr/0003-x.md").expect("dep");
        assert_eq!(
            rec.frontmatter.deprecation_reason.as_deref(),
            Some("too slow")
        );
    }

    #[test]
    fn unknown_status_and_missing_date_are_adr003_at_their_line() {
        let line_of = |raw: &str| {
            let err = parse_adr_str(raw, "doc/adr/0003-x.md").expect_err("invalid");
            err.to_diagnostic().line_start
        };
        assert_eq!(line_of(&doc("Maybe")), Some(5));
        let undated = doc("Accepted").replace("Date: 2020-01-02", "Once");
        assert_eq!(line_of(&undated), Some(1));
        let odd = doc("Accepted").replace("2020-01-02", "02/01/2020");
        assert_eq!(line_of(&odd), Some(3));
    }

    #[test]
    fn lifecycle_text_is_status_and_date_only() {
        let later = doc("Superceded by [4. Y](0004-y.md)").replace("01-02", "03-04");
        assert_eq!(
            without_lifecycle_text(&doc("Accepted")).trim(),
            without_lifecycle_text(&later).trim()
        );
        let edited = doc("Accepted").replace("C.", "D.");
        assert_ne!(
            without_lifecycle_text(&doc("Accepted")),
            without_lifecycle_text(&edited)
        );
    }
}
