//! Dual Format v1 (`MADR 2.1.2`) and Format v2 (`YAML` frontmatter) ADR parser and writer.
//!
//! Format detection is automatic per file: documents beginning with `---\n` or `---\r\n`
//! route to [`crate::parser::frontmatter_v2::parse_v2_record`], while all others route to
//! [`crate::parser::madr_v1::parse_v1_record`], which hands documents that keep their status in a
//! `## Status` section to the read-only `nygard` parser.

pub mod frontmatter_v2;
pub mod lines;
pub mod madr_v1;
pub mod markdown;
pub(crate) mod nygard;
pub mod writer;

use std::fs;
use std::path::{Component, Path, PathBuf};

use thiserror::Error;

use crate::models::{AdrRecord, AuditSeverity, Diagnostic};

use frontmatter_v2::{has_frontmatter_prefix, parse_v2_record};
use lines::parse_filename_identity;
use madr_v1::parse_v1_record;

/// Errors raised while discovering, reading, resolving, or parsing ADR files.
#[derive(Debug, Error)]
pub enum ParseError {
    /// Filesystem read failure when opening an ADR file or scanning `records_dir`.
    #[error("failed to read ADR file '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    /// No ADR file matched the caller's numeric ID, stem, slug, or path query.
    #[error("could not find ADR matching '{query}' in '{records_dir}'")]
    NotFound { query: String, records_dir: String },
    /// Multiple ADR files matched the caller's query (e.g. duplicate stems/IDs).
    #[error("query '{query}' matched multiple ADRs: {}", matches.join(", "))]
    AmbiguousTarget { query: String, matches: Vec<String> },
    #[error("refusing path '{query}' outside configured ADR directory '{records_dir}'")]
    PathTraversal { query: String, records_dir: String },
    /// A command would have to rewrite a record in a format adrkeep only reads.
    #[error(
        "'{file_path}' is a Nygard (adr-tools) record, which adrkeep reads but does not change"
    )]
    ReadOnlyFormat { file_path: String },
    /// Structural or core metadata defect (`ADR003`) with exact 1-indexed line bounds.
    #[error("ADR003 in '{file_path}' at line {line_start}: {message}")]
    Adr003 {
        file_path: String,
        line_start: usize,
        line_end: usize,
        message: String,
        remediation_hint: String,
    },
}

impl ParseError {
    /// Constructs a single-line `ADR003` parse error clamped to line >= 1.
    pub fn adr003(
        file_path: impl Into<String>,
        line: usize,
        message: impl Into<String>,
        remediation_hint: impl Into<String>,
    ) -> Self {
        let clamped = line.max(1);
        Self::Adr003 {
            file_path: file_path.into(),
            line_start: clamped,
            line_end: clamped,
            message: message.into(),
            remediation_hint: remediation_hint.into(),
        }
    }

    /// Maps parse errors to CLI exit codes (`1` for `ADR003` data errors, `2` for usage/I/O errors).
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Adr003 { .. } => 1,
            Self::Io { .. }
            | Self::NotFound { .. }
            | Self::AmbiguousTarget { .. }
            | Self::PathTraversal { .. }
            | Self::ReadOnlyFormat { .. } => 2,
        }
    }

    /// Converts this error into a structured [`Diagnostic`] for `--json` envelopes.
    pub fn to_diagnostic(&self) -> Diagnostic {
        match self {
            Self::Adr003 {
                file_path,
                line_start,
                line_end,
                message,
                remediation_hint,
            } => Diagnostic {
                code: "ADR003".to_string(),
                severity: AuditSeverity::Error,
                file_path: Some(file_path.clone()),
                line_start: Some(*line_start),
                line_end: Some(*line_end),
                message: message.clone(),
                remediation_hint: Some(remediation_hint.clone()),
            },
            Self::NotFound { query, .. } => Diagnostic {
                code: "ADR_NOT_FOUND".to_string(),
                severity: AuditSeverity::Error,
                file_path: None,
                line_start: None,
                line_end: None,
                message: self.to_string(),
                remediation_hint: Some(format!(
                    "Run `adrkeep list --json` to inspect valid ADR IDs and filenames instead of '{query}'."
                )),
            },
            Self::AmbiguousTarget { .. } => Diagnostic {
                code: "AMBIGUOUS_ADR_TARGET".to_string(),
                severity: AuditSeverity::Error,
                file_path: None,
                line_start: None,
                line_end: None,
                message: self.to_string(),
                remediation_hint: Some(
                    "Provide a full 4-digit ID, filename stem, or file path.".to_string(),
                ),
            },
            Self::PathTraversal { .. } => Diagnostic {
                code: "PATH_TRAVERSAL".to_string(),
                severity: AuditSeverity::Error,
                file_path: None,
                line_start: None,
                line_end: None,
                message: self.to_string(),
                remediation_hint: Some(
                    "Specify an ADR numeric ID, filename stem, or relative path within the configured records_dir."
                        .to_string(),
                ),
            },
            Self::ReadOnlyFormat { file_path } => Diagnostic {
                code: "READ_ONLY_FORMAT".to_string(),
                severity: AuditSeverity::Error,
                file_path: Some(file_path.clone()),
                line_start: None,
                line_end: None,
                message: self.to_string(),
                remediation_hint: Some(
                    "Edit its `## Status` section by hand, for example `Superseded by [5. New title](0005-new-title.md)`."
                        .to_string(),
                ),
            },
            Self::Io { path, .. } => Diagnostic {
                code: "IO_ERROR".to_string(),
                severity: AuditSeverity::Error,
                file_path: Some(path.clone()),
                line_start: None,
                line_end: None,
                message: self.to_string(),
                remediation_hint: Some("Verify the file path exists and is readable UTF-8.".to_string()),
            },
        }
    }
}

/// UTF-8 byte order mark that some Windows editors write at the start of a file.
pub const UTF8_BOM: char = '\u{feff}';

/// Returns `content` without a leading UTF-8 BOM.
pub fn strip_bom(content: &str) -> &str {
    content.strip_prefix(UTF8_BOM).unwrap_or(content)
}

/// Parses an in-memory ADR Markdown document, auto-detecting Format v2 vs Format v1.
///
/// A leading UTF-8 BOM is ignored.
pub fn parse_adr_str(content: &str, file_path: &str) -> Result<AdrRecord, ParseError> {
    let content = strip_bom(content);
    if has_frontmatter_prefix(content) {
        parse_v2_record(content, file_path)
    } else {
        parse_v1_record(content, file_path)
    }
}

/// Reads and parses an ADR file on disk, normalizing `file_path` relative to `repo_root`.
pub fn parse_adr_file(repo_root: &Path, path: &Path) -> Result<AdrRecord, ParseError> {
    let raw = fs::read_to_string(path).map_err(|source| ParseError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let canon_root = repo_root
        .canonicalize()
        .unwrap_or_else(|_| repo_root.to_path_buf());
    let rel_path = path
        .strip_prefix(repo_root)
        .or_else(|_| path.strip_prefix(&canon_root))
        .unwrap_or(path);
    let rel = rel_path.to_string_lossy().replace('\\', "/");
    parse_adr_str(&raw, &rel)
}

/// Returns `true` for non-ADR helper files kept next to records: `index.md`, `README.md`,
/// `TOC.md`, and un-numbered `*template*.md` files (`template.md`, `adr-template.md`).
/// A numbered or `XXXX-` record is never a helper, whatever its slug says.
fn is_helper_file(path: &Path, lower_name: &str) -> bool {
    if matches!(lower_name, "index.md" | "readme.md" | "toc.md") {
        return true;
    }
    let (numeric_id, is_draft_xxxx, _) = parse_filename_identity(path);
    let stem = lower_name.strip_suffix(".md").unwrap_or(lower_name);
    // Only names that *are* a template (`template`, `adr-template`, `template_madr`), not a
    // record that mentions templates (`use-templates-for-x`).
    let is_template_name = stem == "template"
        || stem.ends_with("-template")
        || stem.ends_with("_template")
        || stem.starts_with("template-")
        || stem.starts_with("template_");
    numeric_id.is_none() && !is_draft_xxxx && is_template_name
}

/// Lists sorted ADR `*.md` paths inside `records_dir`, skipping non-ADR helper files
/// (see `is_helper_file`).
///
/// Returns an empty `Vec` when `records_dir` does not exist yet.
pub fn discover_adr_files(records_dir: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    if !records_dir.exists() {
        return Ok(Vec::new());
    }
    let canonical_records = records_dir.canonicalize()?;
    let mut files = Vec::new();
    for entry in fs::read_dir(&canonical_records)? {
        let entry = entry?;
        let path = entry.path();
        let Ok(canonical_entry) = path.canonicalize() else {
            continue;
        };
        if !canonical_entry.starts_with(&canonical_records) || !canonical_entry.is_file() {
            continue;
        }
        let Some(ext) = canonical_entry.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !ext.eq_ignore_ascii_case("md") {
            continue;
        }
        let name = canonical_entry
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if is_helper_file(&canonical_entry, &name) {
            continue;
        }
        files.push(canonical_entry);
    }
    files.sort();
    Ok(files)
}

fn normalize_numeric_query(query: &str) -> Option<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let num: u32 = trimmed.parse().ok()?;
    if num > 9999 {
        return None;
    }
    Some(format!("{num:04}"))
}

fn has_traversal_syntax(raw: &str) -> bool {
    let p = Path::new(raw);
    if p.is_absolute()
        || p.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return true;
    }
    raw.split(['/', '\\']).any(|seg| seg == "..")
}

/// Resolves a user/agent ADR query to a concrete file inside `repo_root` / `records_dir`.
///
/// Resolution order:
/// 1. Direct file path relative to `repo_root` or `records_dir`.
/// 2. 4-digit numeric ID match (supporting shorthand integers like `"42"` -> `"0042"`).
/// 3. Case-insensitive filename stem or slug match.
pub fn resolve_adr_target(
    repo_root: &Path,
    records_dir: &Path,
    query: &str,
) -> Result<PathBuf, ParseError> {
    let trimmed = query.trim();
    let records_display = records_dir.display().to_string();
    if trimmed.is_empty() {
        return Err(ParseError::NotFound {
            query: trimmed.to_string(),
            records_dir: records_display,
        });
    }

    let canonical_records = if records_dir.exists() {
        Some(
            records_dir
                .canonicalize()
                .map_err(|source| ParseError::Io {
                    path: records_display.clone(),
                    source,
                })?,
        )
    } else {
        None
    };

    let candidate_paths: Vec<PathBuf> = if Path::new(trimmed).is_absolute() {
        vec![PathBuf::from(trimmed)]
    } else {
        vec![repo_root.join(trimmed), records_dir.join(trimmed)]
    };

    for candidate in &candidate_paths {
        if let Ok(canon) = candidate.canonicalize() {
            if let Some(ref canon_records) = canonical_records {
                if canon.starts_with(canon_records) {
                    if canon.is_file() {
                        return Ok(canon);
                    }
                    continue;
                }
            }
            return Err(ParseError::PathTraversal {
                query: trimmed.to_string(),
                records_dir: records_display,
            });
        }
    }

    if has_traversal_syntax(trimmed) {
        return Err(ParseError::PathTraversal {
            query: trimmed.to_string(),
            records_dir: records_display,
        });
    }

    let candidates = discover_adr_files(records_dir).map_err(|source| ParseError::Io {
        path: records_display.clone(),
        source,
    })?;

    let target_num = normalize_numeric_query(trimmed);
    let mut matches = Vec::new();

    for path in candidates {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let (num_id, _, slug) = parse_filename_identity(&path);
        let num_hit = target_num.is_some() && num_id == target_num;
        let stem_hit = stem.eq_ignore_ascii_case(trimmed) || slug.eq_ignore_ascii_case(trimmed);
        if num_hit || stem_hit {
            matches.push(path);
        }
    }

    match matches.len() {
        0 => Err(ParseError::NotFound {
            query: trimmed.to_string(),
            records_dir: records_display,
        }),
        1 => Ok(matches.remove(0)),
        _ => Err(ParseError::AmbiguousTarget {
            query: trimmed.to_string(),
            matches: matches.iter().map(|p| p.display().to_string()).collect(),
        }),
    }
}

#[cfg(test)]
mod tests {
    // Issue #80: a UTF-8 BOM must not change format detection.
    #[test]
    fn bom_prefixed_records_parse_in_both_formats() {
        let v1 = "\u{feff}# BOM Title\r\n\r\n* Status: accepted\r\n* Date: 2020-01-01\r\n";
        let rec = parse_adr_str(v1, "docs/adr/0004-bom-title.md").expect("v1");
        assert_eq!(rec.title, "BOM Title");
        let v2 = "\u{feff}---\nstatus: accepted\ndate: 2020-01-01\n---\n\n# BOM Two\n";
        let rec = parse_adr_str(v2, "docs/adr/0005-bom-two.md").expect("v2");
        assert_eq!(
            rec.format_version,
            crate::models::FormatVersion::V2Frontmatter
        );
    }

    // Issue #147: MADR 3/4 status spellings normalize like Format v1.
    #[test]
    fn v2_status_spellings_normalize() {
        let doc = |status: &str| format!("---\nstatus: {status}\ndate: 2020-01-01\n---\n\n# T\n");
        let rec = parse_adr_str(&doc("Accepted"), "docs/adr/0001-t.md").expect("cap");
        assert_eq!(rec.frontmatter.status, crate::models::AdrStatus::Accepted);
        let rec = parse_adr_str(&doc("superseded by 0003"), "docs/adr/0001-t.md").expect("sup");
        assert_eq!(rec.frontmatter.superseded_by.as_deref(), Some("0003"));
        let rec = parse_adr_str(&doc("'deprecated: too slow'"), "docs/adr/0001-t.md").expect("dep");
        assert_eq!(
            rec.frontmatter.deprecation_reason.as_deref(),
            Some("too slow")
        );
        let err = parse_adr_str(&doc("maybe"), "docs/adr/0001-t.md").expect_err("bad");
        assert!(err.to_string().contains("maybe"), "{err}");
        let null_link =
            "---\nstatus: superseded by 0003\nsuperseded_by: null\ndate: 2020-01-01\n---\n\n# T\n";
        let rec = parse_adr_str(null_link, "docs/adr/0001-t.md").expect("null");
        assert_eq!(rec.frontmatter.superseded_by.as_deref(), Some("0003"));
        let rec = parse_adr_str(&doc("superseded by 0003"), "docs/adr/0001-t.md").expect("sup");
        let link = rec
            .links
            .iter()
            .find(|l| l.target_numeric_id == "0003")
            .expect("link");
        assert_eq!(
            link.line_number, 2,
            "inferred link points at the status line"
        );
    }

    // Issue #145: helper files are skipped, numbered records never are.
    #[test]
    fn helper_files_are_skipped_but_numbered_records_are_not() {
        let dir = tempfile::TempDir::new().expect("tmp");
        for name in [
            "adr-template.md",
            "TOC.md",
            "template.md",
            "0012-adopt-template-engine.md",
            "XXXX-template-pack.md",
            "use-templates-for-reports.md",
        ] {
            fs::write(dir.path().join(name), "x").expect("write");
        }
        let names: Vec<String> = discover_adr_files(dir.path())
            .expect("discover")
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "0012-adopt-template-engine.md",
                "XXXX-template-pack.md",
                "use-templates-for-reports.md"
            ]
        );
    }

    use super::*;
    use crate::models::{AdrStatus, FormatVersion};
    use proptest::prelude::*;
    use tempfile::TempDir;
    use writer::{apply_patch, MutationPatch};

    #[test]
    fn resolve_target_handles_numeric_shorthand_stem_and_path() {
        let dir = TempDir::new().expect("tempdir");
        let adr_dir = dir.path().join("docs/adr");
        fs::create_dir_all(&adr_dir).expect("mkdir");
        fs::write(adr_dir.join("0042-use-rust.md"), "# Use Rust\n").expect("write");
        fs::write(adr_dir.join("XXXX-draft-thing.md"), "# Draft Thing\n").expect("write");
        fs::write(adr_dir.join("index.md"), "# Index\n").expect("write");

        let by_short = resolve_adr_target(dir.path(), &adr_dir, "42").expect("resolve 42");
        assert!(by_short.ends_with("0042-use-rust.md"));

        let by_stem =
            resolve_adr_target(dir.path(), &adr_dir, "XXXX-draft-thing").expect("resolve stem");
        assert!(by_stem.ends_with("XXXX-draft-thing.md"));

        let discovered = discover_adr_files(&adr_dir).expect("discover");
        assert_eq!(discovered.len(), 2);
    }

    #[test]
    fn resolve_target_and_discover_block_cwe22_path_traversal_and_escape_symlinks() {
        let dir = TempDir::new().expect("tempdir");
        let adr_dir = dir.path().join("docs/adr");
        fs::create_dir_all(&adr_dir).expect("mkdir");
        let secret = dir.path().join("secret.md");
        fs::write(&secret, "# Secret\n").expect("write secret");
        fs::write(adr_dir.join("0001-safe.md"), "# Safe\n").expect("write safe");

        for traversal in [
            "/etc/hostname",
            "../../secret.md",
            "secret.md",
            "../secret.md",
        ] {
            let err = resolve_adr_target(dir.path(), &adr_dir, traversal)
                .expect_err("traversal must fail");
            assert!(
                matches!(err, ParseError::PathTraversal { .. }),
                "expected PathTraversal for '{traversal}', got {err:?}"
            );
            assert_eq!(err.exit_code(), 2);
            assert_eq!(err.to_diagnostic().code, "PATH_TRAVERSAL");
        }

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&secret, adr_dir.join("0002-escape.md")).expect("symlink");
            let discovered = discover_adr_files(&adr_dir).expect("discover");
            assert_eq!(discovered.len(), 1);
            assert!(discovered[0].ends_with("0001-safe.md"));

            let err = resolve_adr_target(dir.path(), &adr_dir, "0002-escape.md")
                .expect_err("symlink escape must fail");
            assert!(matches!(err, ParseError::PathTraversal { .. }));
        }
    }

    proptest! {
        #[test]
        fn v2_patch_and_reparse_roundtrip_preserves_title_and_status(
            raw_title in "[A-Za-z0-9][A-Za-z0-9 ]{2,25}",
            body_line in "[A-Za-z0-9 ,.]{5,40}",
        ) {
            let title = raw_title.trim().to_string();
            let doc = format!(
                "---\nstatus: proposed\ndate: 2026-01-10\n---\n\n# {title}\n\n## Context\n\n{body_line}\n"
            );
            let patch = MutationPatch {
                status: Some(AdrStatus::Accepted),
                date: Some("2026-12-11".to_string()),
                ..Default::default()
            };
            let mutated = apply_patch(&doc, FormatVersion::V2Frontmatter, &patch, "t.md").expect("patch");
            let parsed = parse_adr_str(&mutated, "docs/adr/0001-test.md").expect("reparse");
            prop_assert_eq!(parsed.title, title);
            prop_assert_eq!(parsed.frontmatter.status, AdrStatus::Accepted);
            prop_assert_eq!(parsed.frontmatter.date, "2026-12-11");
            prop_assert_eq!(parsed.sections[0].body_markdown.as_str(), body_line.trim());
        }
    }
}
