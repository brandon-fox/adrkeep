//! Repository-wide `.gitignore`-aware file walker for `ADR010` and `ADR011`.
//!
//! Uses `ignore::WalkBuilder` and `globset` in a single filesystem pass to verify
//! that frontmatter `affects:` globs match at least one active file (`ADR010`) and
//! that source comments referencing `ADR-NNNN` do not point to rejected,
//! deprecated, superseded, or nonexistent records (`ADR011`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use globset::{Glob, GlobMatcher};
use ignore::WalkBuilder;

use crate::config::ResolvedConfig;
use crate::lifecycle::rel_path;
use crate::models::{AdrRecord, AdrStatus, AuditFinding, AuditSeverity};

use super::rules::{finding, is_record_grandfathered, ParsedAuditDoc};

// Cap per-file reads for citation scanning so large generated/vendored assets do
// not slow down audits or inflate memory usage.
const MAX_CITATION_SCAN_BYTES: u64 = 512 * 1024;

pub(crate) struct RepoScanResult {
    pub(crate) scanned_source_files: usize,
    pub(crate) findings: Vec<AuditFinding>,
}

struct CompiledScope<'a> {
    doc: &'a ParsedAuditDoc,
    pattern: &'a str,
    matcher: GlobMatcher,
    matched: bool,
}

// Exclude ADR records themselves, BDD/SDD spec fixtures, tests, and top-level
// README/CHANGELOG prose so example IDs in test fixtures do not trigger ADR011.
fn is_source_file_for_citations(rel: &str, records_dir: &str) -> bool {
    let norm_records = records_dir.trim_matches('/');
    if !norm_records.is_empty()
        && (rel == norm_records || rel.starts_with(&format!("{norm_records}/")))
    {
        return false;
    }
    !(rel.starts_with("tests/")
        || rel.starts_with("openspec/")
        || rel.starts_with("specs/")
        || rel.starts_with("schemas/")
        || rel == "README.md"
        || rel == "CHANGELOG.md"
        // adrkeep's own config files are not source code.
        || rel == ".adr.toml"
        || rel == ".adr")
}

fn is_citation_comment_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("//")
        || trimmed.starts_with('#')
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
        || trimmed.starts_with("--")
        || trimmed.starts_with("<!--")
        || line.contains("// ADR-")
        || line.contains("# ADR-")
        || line.contains("/* ADR-")
}

fn extract_adr_citations(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut ids = Vec::new();
    let mut pos = 0usize;
    while let Some(offset) = line[pos..].find("ADR-") {
        let idx = pos + offset;
        let id_start = idx + 4;
        if id_start + 4 <= bytes.len() {
            let digits = &bytes[id_start..id_start + 4];
            let next_ok = id_start + 4 == bytes.len() || !bytes[id_start + 4].is_ascii_digit();
            if next_ok && digits.iter().all(u8::is_ascii_digit) {
                if let Ok(id) = String::from_utf8(digits.to_vec()) {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        pos = id_start;
    }
    ids
}

/// Yields `(1-based line, cited ID)` for every `ADR-NNNN` in a source comment of `text`,
/// stopping Rust files at their inline `#[cfg(test)]` module so unit-test fixtures do not count.
pub(crate) fn comment_citations(rel: &str, text: &str) -> Vec<(usize, String)> {
    let is_rust = rel.ends_with(".rs");
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        if is_rust && line.trim() == "#[cfg(test)]" {
            break;
        }
        if line.contains("ADR-") && is_citation_comment_line(line) {
            out.extend(
                extract_adr_citations(line)
                    .into_iter()
                    .map(|id| (idx + 1, id)),
            );
        }
    }
    out
}

fn scan_file_citations(
    rel: &str,
    text: &str,
    by_id: &BTreeMap<&str, &AdrRecord>,
    out: &mut Vec<AuditFinding>,
) {
    for (line_num, id) in comment_citations(rel, text) {
        match by_id.get(id.as_str()) {
            None => out.push(AuditFinding {
                rule_id: "ADR011".to_string(),
                severity: AuditSeverity::Warning,
                file_path: rel.to_string(),
                adr_id: Some(id.clone()),
                line_start: line_num,
                line_end: line_num,
                is_grandfathered: false,
                message: format!("Source comment cites missing ADR-{id}."),
                remediation_hint: "Update or remove the stale ADR reference in source code."
                    .to_string(),
            }),
            Some(rec)
                if matches!(
                    rec.frontmatter.status,
                    AdrStatus::Rejected | AdrStatus::Deprecated | AdrStatus::Superseded
                ) =>
            {
                let extra = match rec.frontmatter.superseded_by {
                    Some(ref next) => format!(" (superseded by ADR-{next})"),
                    None => String::new(),
                };
                out.push(AuditFinding {
                    rule_id: "ADR011".to_string(),
                    severity: AuditSeverity::Warning,
                    file_path: rel.to_string(),
                    adr_id: Some(id.clone()),
                    line_start: line_num,
                    line_end: line_num,
                    is_grandfathered: false,
                    message: format!(
                        "Source comment cites {} ADR-{id}{extra}.",
                        rec.frontmatter.status.as_str()
                    ),
                    remediation_hint: "Review source code against the superseding or active ADR."
                        .to_string(),
                });
            }
            Some(_) => {}
        }
    }
}

/// Walks every repository file once, calling `on_file` with its entry and repo-relative path.
/// Respects `.gitignore` / `.ignore` and skips `.git/`. Dot-files and dot-directories
/// (`.github/`, `.pre-commit-config.yaml`) are real repository files, so `hidden(false)` keeps
/// them visible to `affects` globs and citation scanning. Entries the walker cannot read go
/// to `on_error` as `path: reason`.
pub(crate) fn walk_repo_files(
    repo_root: &Path,
    mut on_file: impl FnMut(&ignore::DirEntry, &str),
    mut on_error: impl FnMut(String),
) {
    let walker = WalkBuilder::new(repo_root)
        .hidden(false)
        .filter_entry(|entry| entry.file_name() != ".git")
        .build();
    for item in walker {
        match item {
            Ok(entry) if entry.file_type().is_some_and(|ft| ft.is_file()) => {
                let rel = rel_path(repo_root, entry.path());
                on_file(&entry, &rel);
            }
            Ok(_) => {}
            Err(err) => on_error(err.to_string()),
        }
    }
}

/// Reads `rel` for citation scanning when it is a source file (not records, tests, specs or
/// schemas) no larger than the scan cap and valid UTF-8.
pub(crate) fn read_citation_source(
    entry: &ignore::DirEntry,
    rel: &str,
    records_dir: &str,
) -> Option<String> {
    if !is_source_file_for_citations(rel, records_dir) {
        return None;
    }
    if entry
        .metadata()
        .is_ok_and(|m| m.len() > MAX_CITATION_SCAN_BYTES)
    {
        return None;
    }
    fs::read_to_string(entry.path()).ok()
}

pub(crate) fn scan_repo_globs_and_citations(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    docs: &[ParsedAuditDoc],
) -> RepoScanResult {
    let mut scopes = Vec::new();
    for doc in docs {
        for pat in &doc.record.frontmatter.affects {
            if let Ok(glob) = Glob::new(pat) {
                scopes.push(CompiledScope {
                    doc,
                    pattern: pat.as_str(),
                    matcher: glob.compile_matcher(),
                    matched: false,
                });
            }
        }
    }

    let by_id: BTreeMap<&str, &AdrRecord> = docs
        .iter()
        .filter_map(|d| d.record.numeric_id.as_deref().map(|id| (id, &d.record)))
        .collect();

    let mut scanned_source_files = 0usize;
    let mut findings = Vec::new();

    walk_repo_files(
        repo_root,
        |entry, rel| {
            for scope in &mut scopes {
                if !scope.matched && scope.matcher.is_match(rel) {
                    scope.matched = true;
                }
            }
            if !cfg.scan_code_refs {
                return;
            }
            if let Some(text) = read_citation_source(entry, rel, &cfg.records_dir) {
                scanned_source_files += 1;
                if text.contains("ADR-") {
                    scan_file_citations(rel, &text, &by_id, &mut findings);
                }
            }
        },
        |_| {},
    );

    for scope in scopes {
        if !scope.matched {
            let line = scope
                .doc
                .yaml_key_line("affects", scope.doc.yaml_start_line);
            let grandfathered = is_record_grandfathered(&scope.doc.record, cfg);
            findings.push(finding(
                "ADR010",
                AuditSeverity::Warning,
                &scope.doc.record,
                line,
                grandfathered,
                format!(
                    "Dead affects glob '{}' matches zero non-ignored repository files.",
                    scope.pattern
                ),
                "Update frontmatter affects globs to match active repository paths.",
            ));
        }
    }

    RepoScanResult {
        scanned_source_files,
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::is_source_file_for_citations;

    #[test]
    fn citation_scan_excludes_openspec_and_metadata_directories() {
        assert!(!is_source_file_for_citations(
            "openspec/specs/dual-parser/spec.md",
            "docs/adr"
        ));
        assert!(!is_source_file_for_citations(
            "openspec/changes/add-feature/specs/dual-parser/spec.md",
            "docs/adr"
        ));
        assert!(!is_source_file_for_citations(
            "docs/adr/0001-init.md",
            "docs/adr"
        ));
        assert!(!is_source_file_for_citations(
            "tests/features/m0.feature",
            "docs/adr"
        ));
        assert!(is_source_file_for_citations(
            "crates/adrkeep-core/src/lib.rs",
            "docs/adr"
        ));
        assert!(is_source_file_for_citations("docs/SPEC.md", "docs/adr"));
    }

    // Issue #95: dot-files are scanned like any source, except adrkeep's own config.
    #[test]
    fn citation_scan_reads_dot_files_but_not_adrkeep_config() {
        assert!(is_source_file_for_citations(
            ".github/workflows/ci.yml",
            "docs/adr"
        ));
        assert!(is_source_file_for_citations(
            ".pre-commit-config.yaml",
            "docs/adr"
        ));
        assert!(!is_source_file_for_citations(".adr.toml", "docs/adr"));
        assert!(!is_source_file_for_citations(".adr", "docs/adr"));
        assert!(is_source_file_for_citations("sub/.adr.toml", "docs/adr"));
    }
}
