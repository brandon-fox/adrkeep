//! Format v2 parser for YAML frontmatter (`--- ... ---`) ADR documents.

use std::path::Path;

use crate::models::{AdrFrontmatter, AdrLink, AdrRecord, FormatVersion, LinkRelation};

use super::lines::{is_valid_iso_date, parse_filename_identity, sha256_hex};
use super::markdown::parse_markdown_body;
use super::ParseError;

/// Zero-copy slices separating a Format v2 document's YAML header and Markdown body.
#[derive(Debug)]
pub struct SplitFrontmatter<'a> {
    /// Raw YAML slice between the opening and closing `---` fences.
    pub yaml_slice: &'a str,
    /// 1-indexed line number where YAML content starts (line 2).
    pub yaml_start_line: usize,
    /// Markdown content immediately following the closing `---` line.
    pub body: &'a str,
    /// Number of lines occupied by frontmatter so Markdown lines stay file-relative.
    pub body_line_offset: usize,
}

/// Returns `true` when `content` starts with an opening YAML frontmatter fence (`---\n` or `---\r\n`).
pub fn has_frontmatter_prefix(content: &str) -> bool {
    content.starts_with("---\n") || content.starts_with("---\r\n")
}

/// Largest YAML frontmatter block adrkeep parses; real ADR frontmatter is a few hundred bytes.
pub const MAX_FRONTMATTER_BYTES: usize = 64 * 1024;
/// Deepest `[`/`{` flow nesting adrkeep parses. The YAML parser's time grows quadratically
/// with flow depth, so a small hostile file could otherwise stall every command.
pub const MAX_FLOW_DEPTH: usize = 64;

fn check_yaml_bounds(yaml: &str, file_path: &str) -> Result<(), ParseError> {
    let hint =
        "Keep ADR frontmatter to plain metadata: small, and without deeply nested lists or maps.";
    if yaml.len() > MAX_FRONTMATTER_BYTES {
        return Err(ParseError::adr003(
            file_path,
            1,
            format!(
                "YAML frontmatter is {} bytes, over the {MAX_FRONTMATTER_BYTES}-byte limit.",
                yaml.len()
            ),
            hint,
        ));
    }
    if flow_depth(yaml) > MAX_FLOW_DEPTH {
        return Err(ParseError::adr003(
            file_path,
            1,
            format!("YAML frontmatter nests deeper than {MAX_FLOW_DEPTH} levels."),
            hint,
        ));
    }
    Ok(())
}

/// Deepest `[`/`{` flow nesting in `yaml`, ignoring brackets inside quoted scalars, inside
/// plain scalars (`title: a [b]`) and in comments. Stops counting once past the limit.
fn flow_depth(yaml: &str) -> usize {
    let (mut depth, mut deepest) = (0usize, 0usize);
    // Last non-blank character outside scalars on this line; `None` at the start of a line.
    let mut prev: Option<char> = None;
    let mut after_blank = true;
    let mut chars = yaml.chars().peekable();
    while let Some(c) = chars.next() {
        let blank_before =
            std::mem::replace(&mut after_blank, matches!(c, ' ' | '\t' | '\r' | '\n'));
        let token_start = prev.is_none_or(|p| matches!(p, '[' | '{' | ',' | ':' | '-' | '?'));
        match c {
            '\n' => {
                prev = None;
                continue;
            }
            ' ' | '\t' | '\r' => continue,
            '#' if blank_before => {
                // A comment (`#` after a blank or at line start) runs to the end of the line.
                while chars.next_if(|&n| n != '\n').is_some() {}
                continue;
            }
            '\'' if token_start => {
                // `''` is an escaped quote inside a single-quoted scalar.
                while let Some(n) = chars.next() {
                    if n == '\'' && chars.next_if_eq(&'\'').is_none() {
                        break;
                    }
                }
            }
            '"' if token_start => {
                while let Some(n) = chars.next() {
                    match n {
                        '\\' => {
                            chars.next();
                        }
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '[' | '{' if token_start => {
                depth += 1;
                deepest = deepest.max(depth);
                if deepest > MAX_FLOW_DEPTH {
                    return deepest;
                }
            }
            ']' | '}' if depth > 0 => depth -= 1,
            ':' | ',' => {}
            _ if !token_start => {
                // Inside a plain scalar: skip to the next character that can end it.
                while chars
                    .next_if(|&n| !matches!(n, '\n' | ' ' | '\t' | ',' | ':' | ']' | '}'))
                    .is_some()
                {}
            }
            _ => {}
        }
        prev = Some(c);
    }
    deepest
}

/// Splits a Format v2 document into YAML frontmatter and Markdown body slices.
///
/// Supports both LF and CRLF line endings and reports `ADR003` at line 1 if the
/// opening or closing `---` fence is missing.
pub fn split_frontmatter<'a>(
    content: &'a str,
    file_path: &str,
) -> Result<SplitFrontmatter<'a>, ParseError> {
    let open_len = if content.starts_with("---\r\n") {
        5
    } else if content.starts_with("---\n") {
        4
    } else {
        return Err(ParseError::adr003(
            file_path,
            1,
            "Expected opening YAML frontmatter fence '---'.",
            "Start Format v2 ADR files with '---' on line 1.",
        ));
    };

    let mut pos = open_len;
    let rest = &content[open_len..];

    for (line_num, raw_line) in (2usize..).zip(rest.split_inclusive('\n')) {
        let trimmed = raw_line.trim_end_matches(['\r', '\n']);
        let yaml_end = pos;
        pos += raw_line.len();
        if trimmed == "---" {
            check_yaml_bounds(&content[open_len..yaml_end], file_path)?;
            return Ok(SplitFrontmatter {
                yaml_slice: &content[open_len..yaml_end],
                yaml_start_line: 2,
                body: &content[pos..],
                body_line_offset: line_num,
            });
        }
    }

    Err(ParseError::adr003(
        file_path,
        1,
        "Unclosed YAML frontmatter fence ('---' missing).",
        "Add a closing '---' line after the YAML frontmatter block.",
    ))
}

/// Finds the 1-indexed line number of top-level YAML `key:` inside `yaml_slice`.
pub fn find_yaml_key_line(yaml_slice: &str, key: &str, yaml_start_line: usize) -> usize {
    let prefix = format!("{key}:");
    for (idx, line) in yaml_slice.lines().enumerate() {
        if line.trim_start().starts_with(&prefix) {
            return yaml_start_line + idx;
        }
    }
    yaml_start_line
}

fn build_links(fm: &AdrFrontmatter, yaml_slice: &str, yaml_start_line: usize) -> Vec<AdrLink> {
    let mut links = Vec::new();
    let sup_line = find_yaml_key_line(yaml_slice, "supersedes", yaml_start_line);
    for target in &fm.supersedes {
        links.push(AdrLink {
            target_numeric_id: target.clone(),
            relation_type: LinkRelation::Supersedes,
            is_reciprocal: false,
            line_number: sup_line,
        });
    }
    if let Some(ref target) = fm.superseded_by {
        // A link inferred from `status: superseded by NNNN` points at the status line.
        let key = if yaml_slice.lines().any(|l| {
            l.trim_start()
                .strip_prefix("superseded_by:")
                .is_some_and(|v| !matches!(v.trim(), "" | "~" | "null" | "Null" | "NULL"))
        }) {
            "superseded_by"
        } else {
            "status"
        };
        let by_line = find_yaml_key_line(yaml_slice, key, yaml_start_line);
        links.push(AdrLink {
            target_numeric_id: target.clone(),
            relation_type: LinkRelation::SupersededBy,
            is_reciprocal: false,
            line_number: by_line,
        });
    }
    for (key, targets, relation_type) in [
        ("relates_to", &fm.relates_to, LinkRelation::RelatesTo),
        ("amends", &fm.amends, LinkRelation::Amends),
    ] {
        let line_number = find_yaml_key_line(yaml_slice, key, yaml_start_line);
        links.extend(targets.iter().map(|target| AdrLink {
            target_numeric_id: target.clone(),
            relation_type,
            is_reciprocal: false,
            line_number,
        }));
    }
    links
}

/// Parses a Format v2 (YAML frontmatter + Markdown) ADR string into an [`AdrRecord`].
///
/// Validates YAML syntax, strict `YYYY-MM-DD` calendar dates (`date` and optional
/// `review_after`), and the presence of an H1 `# <Title>` heading.
pub fn parse_v2_record(content: &str, file_path: &str) -> Result<AdrRecord, ParseError> {
    let split = split_frontmatter(content, file_path)?;
    let fm: AdrFrontmatter = deserialize_frontmatter(&split, file_path)?;
    finish_v2_record(content, file_path, &split, fm)
}

/// Rewrites a MADR 3/4 style `status` (`Accepted`, `superseded by 0003`, `deprecated: reason`)
/// to its canonical token, filling `superseded_by` / `deprecation_reason` when absent, the same
/// way Format v1 reads its `* Status:` bullet.
fn normalize_status(
    mapping: &mut serde_yaml::Mapping,
    split: &SplitFrontmatter<'_>,
    file_path: &str,
) -> Result<(), ParseError> {
    let Some(serde_yaml::Value::String(raw)) = mapping.get("status").cloned() else {
        return Ok(());
    };
    let line = find_yaml_key_line(split.yaml_slice, "status", split.yaml_start_line);
    let (status, superseded_by, deprecation_reason) =
        crate::parser::madr_v1::parse_status_value(&raw, line, file_path)?;
    mapping.insert("status".into(), status.as_str().into());
    if let Some(id) = superseded_by {
        if is_absent(mapping, "superseded_by") {
            mapping.insert("superseded_by".into(), id.into());
        }
    }
    if let Some(reason) = deprecation_reason.filter(|r| !r.is_empty()) {
        if is_absent(mapping, "deprecation_reason") {
            mapping.insert("deprecation_reason".into(), reason.into());
        }
    }
    Ok(())
}

// An explicit `key: null` counts as absent, so the status phrase can still fill it.
fn is_absent(mapping: &serde_yaml::Mapping, key: &str) -> bool {
    mapping.get(key).is_none_or(serde_yaml::Value::is_null)
}

pub(crate) fn deserialize_frontmatter(
    split: &SplitFrontmatter<'_>,
    file_path: &str,
) -> Result<AdrFrontmatter, ParseError> {
    let yaml_error = |err: serde_yaml::Error| {
        let line = err.location().map_or(split.yaml_start_line, |loc| {
            split.yaml_start_line + loc.line().saturating_sub(1)
        });
        ParseError::adr003(
            file_path,
            line,
            format!("Invalid YAML frontmatter metadata: {err}"),
            "Ensure frontmatter defines valid 'status' and ISO 'date' (YYYY-MM-DD).",
        )
    };
    let mut value: serde_yaml::Value =
        serde_yaml::from_str(split.yaml_slice).map_err(yaml_error)?;
    let original = value.clone();
    if let serde_yaml::Value::Mapping(ref mut mapping) = value {
        normalize_status(mapping, split, file_path)?;
    }
    // Deserialize from text whenever possible: errors keep the field's own line, and scalars
    // convert the way the text deserializer converts them.
    if value == original {
        return serde_yaml::from_str(split.yaml_slice).map_err(yaml_error);
    }
    if let (serde_yaml::Value::Mapping(old), serde_yaml::Value::Mapping(new)) = (&original, &value)
    {
        if let Some(text) = rewrite_normalized(split.yaml_slice, old, new) {
            return serde_yaml::from_str(&text).map_err(yaml_error);
        }
    }
    serde_yaml::from_value(value).map_err(yaml_error)
}

/// Writes the normalized lifecycle keys back into the YAML text, one line each, leaving every
/// other line where it was. Returns `None` when a key's value spans several lines.
fn rewrite_normalized(
    yaml: &str,
    old: &serde_yaml::Mapping,
    new: &serde_yaml::Mapping,
) -> Option<String> {
    let mut lines: Vec<String> = yaml.lines().map(str::to_string).collect();
    for key in ["status", "superseded_by", "deprecation_reason"] {
        let Some(value) = new.get(key).filter(|v| old.get(key) != Some(*v)) else {
            continue;
        };
        let rendered = serde_yaml::to_string(value).ok()?;
        let rendered = rendered.trim_end();
        if rendered.contains('\n') {
            return None;
        }
        let entry = format!("{key}: {rendered}");
        let prefix = format!("{key}:");
        match lines.iter().position(|l| l.starts_with(&prefix)) {
            Some(i) => {
                let continued = lines
                    .get(i + 1)
                    .is_some_and(|next| next.starts_with([' ', '\t', '-']));
                if continued {
                    return None;
                }
                lines[i] = entry;
            }
            None => lines.push(entry),
        }
    }
    Some(lines.join("\n") + "\n")
}

fn finish_v2_record(
    content: &str,
    file_path: &str,
    split: &SplitFrontmatter<'_>,
    fm: AdrFrontmatter,
) -> Result<AdrRecord, ParseError> {
    if !is_valid_iso_date(&fm.date) {
        let line = find_yaml_key_line(split.yaml_slice, "date", split.yaml_start_line);
        return Err(ParseError::adr003(
            file_path,
            line,
            format!("Invalid calendar date '{}' in frontmatter 'date'.", fm.date),
            "Use a valid ISO-8601 calendar date formatted as YYYY-MM-DD.",
        ));
    }

    if let Some(ref review) = fm.review_after {
        if !is_valid_iso_date(review) {
            let line = find_yaml_key_line(split.yaml_slice, "review_after", split.yaml_start_line);
            return Err(ParseError::adr003(
                file_path,
                line,
                format!("Invalid calendar date '{review}' in frontmatter 'review_after'."),
                "Use a valid ISO-8601 calendar date formatted as YYYY-MM-DD.",
            ));
        }
    }

    let md = parse_markdown_body(split.body, file_path, split.body_line_offset)?;
    let (numeric_id, is_draft_xxxx, slug) = parse_filename_identity(Path::new(file_path));
    let links = build_links(&fm, split.yaml_slice, split.yaml_start_line);

    Ok(AdrRecord {
        adr_uid: file_path.to_string(),
        numeric_id,
        is_draft_xxxx,
        slug,
        file_path: file_path.to_string(),
        format_version: FormatVersion::V2Frontmatter,
        title: md.title,
        frontmatter: fm,
        sections: md.sections,
        links,
        content_sha256: sha256_hex(content),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AdrStatus;

    // A bad field keeps its own line when the status needs no rewriting.
    #[test]
    fn typed_error_points_at_the_offending_field() {
        let doc = "---\nstatus: accepted\ndate: 2026-12-11\nsupersedes: 7\n---\n\n# Bad\n";
        let err = parse_v2_record(doc, "docs/adr/0002-bad.md").expect_err("bad supersedes");
        let ParseError::Adr003 { line_start, .. } = err else {
            panic!("expected ADR003, got {err}");
        };
        assert_eq!(line_start, 4, "{err}");
    }

    // Issue #74: hostile nesting or size is refused before the YAML parser runs.
    #[test]
    fn oversized_or_deeply_nested_frontmatter_is_rejected_fast() {
        let n = 1_000;
        let deep = format!(
            "---\nstatus: accepted\ndate: 2020-01-01\nx: {}{}\n---\n\n# Deep\n",
            "[".repeat(n),
            "]".repeat(n)
        );
        let started = std::time::Instant::now();
        let err = parse_v2_record(&deep, "docs/adr/0002-deep.md").expect_err("deep");
        assert!(err.to_string().contains("nests deeper"), "{err}");
        let big = format!(
            "---\nstatus: accepted\ndate: 2020-01-01\nx: \"{}\"\n---\n\n# Big\n",
            "a".repeat(MAX_FRONTMATTER_BYTES)
        );
        let err = parse_v2_record(&big, "docs/adr/0003-big.md").expect_err("big");
        assert!(err.to_string().contains("limit"), "{err}");
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        let ok = "---\nstatus: accepted\ndate: 2020-01-01\nextra: [[a, b], {k: v}]\n---\n\n# Ok\n";
        parse_v2_record(ok, "docs/adr/0004-ok.md").expect("shallow nesting is fine");
    }

    #[test]
    fn normalized_status_keeps_field_lines_and_scalar_handling() {
        let bad = "---\nstatus: Accepted\ndate: 2026-12-11\nsupersedes: 7\n---\n\n# Bad\n";
        let err = parse_v2_record(bad, "docs/adr/0002-bad.md").expect_err("bad supersedes");
        let ParseError::Adr003 { line_start, .. } = err else {
            panic!("expected ADR003, got {err}");
        };
        assert_eq!(line_start, 4, "{err}");
        let lower = "---\nstatus: accepted\ndate: 2026-12-11\ntags: [123]\n---\n\n# T\n";
        let upper = lower.replace("accepted", "Accepted");
        let a = parse_v2_record(lower, "docs/adr/0002-t.md").map(|r| r.frontmatter.tags);
        let b = parse_v2_record(&upper, "docs/adr/0002-t.md").map(|r| r.frontmatter.tags);
        assert_eq!(a.ok(), b.ok());
    }

    #[test]
    fn null_superseded_by_key_does_not_claim_the_inferred_link() {
        let doc =
            "---\nstatus: superseded by 0003\nsuperseded_by: null\ndate: 2026-12-11\n---\n\n# T\n";
        let rec = parse_v2_record(doc, "docs/adr/0002-t.md").expect("valid");
        assert_eq!(rec.frontmatter.superseded_by.as_deref(), Some("0003"));
        assert_eq!(rec.links[0].line_number, 2);
    }

    #[test]
    fn parses_v2_record_with_exact_section_and_link_lines() {
        let doc = "---\nstatus: accepted\ndate: 2026-12-11\nsupersedes:\n  - \"0001\"\n---\n\n# Modern Format\n\n## Context\n\nDetails.\n";
        let rec = parse_v2_record(doc, "docs/adr/0002-modern-format.md").expect("valid v2");
        assert_eq!(rec.format_version, FormatVersion::V2Frontmatter);
        assert_eq!(rec.frontmatter.status, AdrStatus::Accepted);
        assert_eq!(rec.numeric_id.as_deref(), Some("0002"));
        assert_eq!(rec.links.len(), 1);
        assert_eq!(rec.links[0].line_number, 4);
        assert_eq!(rec.sections[0].line_start, 10);
    }

    #[test]
    fn rejects_impossible_calendar_date_with_line_number() {
        let doc = "---\nstatus: accepted\ndate: 2026-02-30\n---\n\n# Bad Date\n";
        let err = parse_v2_record(doc, "docs/adr/0009-bad.md").expect_err("must fail");
        let diag = err.to_diagnostic();
        assert_eq!(diag.code, "ADR003");
        assert_eq!(diag.line_start, Some(3));
    }
}
