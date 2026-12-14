//! Decision impact view (`adrkeep inspect <ID> --impact`): which files a decision governs
//! through its `affects:` globs, which source comments cite it, and, for a superseded
//! decision, which decision governs those files now.
//!
//! Uses the same rules as audit `ADR010` (gitignore-aware walk, dot-directories included) and
//! `ADR011` (citations in source comments only), so the view and the audit never disagree.

use std::path::Path;

use globset::{Glob, GlobMatcher};
use serde::Serialize;

use crate::audit::repo_scan::{comment_citations, read_citation_source, walk_repo_files};
use crate::config::ResolvedConfig;
use crate::lifecycle::{ensure_unique_ids, rel_path, LifecycleError};
use crate::lineage::{load_records, record_id, LineageGraph};
use crate::models::{AdrRecord, AdrStatus};

/// Files listed per glob; `matched_files` still counts every match.
pub const MAX_LISTED_FILES: usize = 50;

/// One `affects:` glob and the repository files it matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GlobImpact {
    pub glob: String,
    /// Every matching file, counted.
    pub matched_files: usize,
    /// The first [`MAX_LISTED_FILES`] matches, sorted.
    pub files: Vec<String>,
}

/// One source comment citing the decision.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Citation {
    pub path: String,
    pub line: usize,
}

/// The decision that now governs a superseded one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GoverningDecision {
    pub id: String,
    pub title: String,
    pub status: AdrStatus,
    pub path: String,
}

/// Payload of `adrkeep inspect <ID> --impact --json` (`schemas/impact.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImpactReport {
    pub id: String,
    pub title: String,
    pub status: AdrStatus,
    pub path: String,
    /// Set when the decision is superseded and its chain reaches a current decision.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub governed_by: Option<GoverningDecision>,
    pub globs: Vec<GlobImpact>,
    pub citations: Vec<Citation>,
    /// Paths the walk could not read, so counts and citations may be incomplete there.
    /// Omitted when empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unreadable: Vec<String>,
}

struct Scope {
    glob: String,
    matcher: Option<GlobMatcher>,
    files: Vec<String>,
}

/// Builds the impact view for the record at `record_path` (already resolved from the user's
/// target). Fails closed with `ADR001` on duplicate IDs, since citations are keyed by ID.
pub fn inspect_impact(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    record_path: &Path,
) -> Result<ImpactReport, LifecycleError> {
    let records = load_records(repo_root, cfg)?;
    ensure_unique_ids(&records)?;
    let wanted = rel_path(repo_root, record_path);
    let rec = records
        .iter()
        .find(|r| r.file_path == wanted)
        .ok_or_else(|| LifecycleError::InvalidInput {
            message: format!("'{wanted}' is not a record under records_dir."),
            hint: "Pass an ADR ID, filename stem, or a path inside records_dir.".to_string(),
        })?;
    let graph = LineageGraph::from_records(&records);
    let id = record_id(rec);
    let governed_by = graph.governing_successor(&id).map(|n| GoverningDecision {
        id: n.id.clone(),
        title: n.title.clone(),
        status: n.status,
        path: n.path.clone(),
    });
    let scanned = scan(repo_root, cfg, rec);
    Ok(ImpactReport {
        id,
        title: rec.title.clone(),
        status: rec.frontmatter.status,
        path: rec.file_path.clone(),
        governed_by,
        globs: scanned.globs,
        citations: scanned.citations,
        unreadable: scanned.unreadable,
    })
}

struct ScanResult {
    globs: Vec<GlobImpact>,
    citations: Vec<Citation>,
    unreadable: Vec<String>,
}

/// One walk for globs and citations. Citations are always scanned: an explicit impact query
/// is not governed by the audit-only `scan_code_refs` toggle.
fn scan(repo_root: &Path, cfg: &ResolvedConfig, rec: &AdrRecord) -> ScanResult {
    let mut scopes: Vec<Scope> = rec
        .frontmatter
        .affects
        .iter()
        .map(|g| Scope {
            glob: g.clone(),
            matcher: Glob::new(g).ok().map(|m| m.compile_matcher()),
            files: Vec::new(),
        })
        .collect();
    let cited_id = rec.numeric_id.as_deref();
    let mut citations = Vec::new();
    let mut unreadable = Vec::new();

    walk_repo_files(
        repo_root,
        |entry, rel| {
            for scope in &mut scopes {
                if scope.matcher.as_ref().is_some_and(|m| m.is_match(rel)) {
                    scope.files.push(rel.to_string());
                }
            }
            let Some(id) = cited_id else { return };
            let Some(text) = read_citation_source(entry, rel, &cfg.records_dir) else {
                return;
            };
            citations.extend(
                comment_citations(rel, &text)
                    .into_iter()
                    .filter(|(_, cited)| cited == id)
                    .map(|(line, _)| Citation {
                        path: rel.to_string(),
                        line,
                    }),
            );
        },
        |err| unreadable.push(err),
    );

    citations.sort();
    unreadable.sort();
    let globs = scopes
        .into_iter()
        .map(|mut s| {
            s.files.sort();
            let matched_files = s.files.len();
            s.files.truncate(MAX_LISTED_FILES);
            GlobImpact {
                glob: s.glob,
                matched_files,
                files: s.files,
            }
        })
        .collect();
    ScanResult {
        globs,
        citations,
        unreadable,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    fn write(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        fs::write(p, body).expect("write");
    }

    fn repo() -> (TempDir, ResolvedConfig) {
        let dir = TempDir::new().expect("tempdir");
        write(dir.path(), ".adr.toml", "records_dir = \"docs/adr\"\n");
        write(
            dir.path(),
            "docs/adr/0001-old.md",
            "---\nstatus: superseded\ndate: 2026-01-01\nsuperseded_by: \"0002\"\naffects:\n- src/db/**\n---\n\n# Old\n",
        );
        write(
            dir.path(),
            "docs/adr/0002-new.md",
            "---\nstatus: accepted\ndate: 2026-02-01\nsupersedes:\n- \"0001\"\naffects:\n- src/db/**\n- missing/**\n---\n\n# New\n",
        );
        write(dir.path(), "src/db/pool.rs", "// Pool per ADR-0002.\nfn a() {}\n// see ADR-0001\n#[cfg(test)]\n// ADR-0002 fixture\n");
        write(dir.path(), "src/db/conn.rs", "fn b() {}\n");
        write(dir.path(), "tests/db.rs", "// ADR-0002 in a test\n");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        (dir, cfg)
    }

    #[test]
    fn lists_glob_matches_and_comment_citations() {
        let (dir, cfg) = repo();
        let r = inspect_impact(dir.path(), &cfg, &dir.path().join("docs/adr/0002-new.md"))
            .expect("impact");
        assert_eq!(r.id, "0002");
        assert!(r.governed_by.is_none());
        assert_eq!(r.globs[0].glob, "src/db/**");
        assert_eq!(r.globs[0].matched_files, 2);
        assert_eq!(r.globs[0].files, ["src/db/conn.rs", "src/db/pool.rs"]);
        assert_eq!(r.globs[1].matched_files, 0);
        assert_eq!(
            r.citations,
            [Citation {
                path: "src/db/pool.rs".to_string(),
                line: 1
            }]
        );
    }

    #[test]
    fn superseded_decision_names_its_governing_successor() {
        let (dir, cfg) = repo();
        let r = inspect_impact(dir.path(), &cfg, &dir.path().join("docs/adr/0001-old.md"))
            .expect("impact");
        let gov = r.governed_by.expect("governed_by");
        assert_eq!(gov.id, "0002");
        assert_eq!(gov.status, AdrStatus::Accepted);
        assert_eq!(r.citations.len(), 1);
        assert_eq!(r.citations[0].line, 3);
    }

    #[test]
    fn duplicate_ids_and_paths_outside_records_dir_are_refused() {
        let (dir, cfg) = repo();
        let err = inspect_impact(dir.path(), &cfg, &dir.path().join("src/db/pool.rs"))
            .expect_err("not a record");
        assert_eq!(err.exit_code(), 2);
        write(
            dir.path(),
            "docs/adr/0002-clash.md",
            "---\nstatus: accepted\ndate: 2026-02-01\n---\n\n# Clash\n",
        );
        let err = inspect_impact(dir.path(), &cfg, &dir.path().join("docs/adr/0002-new.md"))
            .expect_err("ambiguous");
        assert_eq!(err.to_diagnostic().code, "ADR001");
    }

    #[test]
    fn citations_are_scanned_even_when_audit_code_refs_are_off() {
        let (dir, mut cfg) = repo();
        cfg.scan_code_refs = false;
        let r = inspect_impact(dir.path(), &cfg, &dir.path().join("docs/adr/0002-new.md"))
            .expect("impact");
        assert_eq!(r.citations.len(), 1);
        assert!(r.unreadable.is_empty());
    }

    #[test]
    fn format_v1_records_report_citations_without_globs() {
        let (dir, cfg) = repo();
        write(
            dir.path(),
            "docs/adr/0003-legacy.md",
            "# Legacy choice\n\n* Status: accepted\n* Date: 2020-01-01\n\n## Decision Outcome\n\nX.\n",
        );
        write(dir.path(), "src/legacy.py", "# per ADR-0003\n");
        let r = inspect_impact(
            dir.path(),
            &cfg,
            &dir.path().join("docs/adr/0003-legacy.md"),
        )
        .expect("impact");
        assert!(r.globs.is_empty());
        assert_eq!(r.citations[0].path, "src/legacy.py");
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_directories_are_reported_not_hidden() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, cfg) = repo();
        let locked = dir.path().join("src/locked");
        fs::create_dir_all(&locked).expect("mkdir");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");
        let readable_by_root = fs::read_dir(&locked).is_ok();
        let r = inspect_impact(dir.path(), &cfg, &dir.path().join("docs/adr/0002-new.md"));
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("restore");
        let r = r.expect("impact");
        if !readable_by_root {
            assert_eq!(r.unreadable.len(), 1, "{:?}", r.unreadable);
            assert!(r.unreadable[0].contains("locked"));
        }
    }

    #[test]
    fn lists_at_most_the_cap_but_counts_every_match() {
        let (dir, cfg) = repo();
        for n in 0..(MAX_LISTED_FILES + 5) {
            write(dir.path(), &format!("src/db/gen/f{n:03}.rs"), "");
        }
        let r = inspect_impact(dir.path(), &cfg, &dir.path().join("docs/adr/0002-new.md"))
            .expect("impact");
        assert_eq!(r.globs[0].matched_files, MAX_LISTED_FILES + 7);
        assert_eq!(r.globs[0].files.len(), MAX_LISTED_FILES);
    }
}
