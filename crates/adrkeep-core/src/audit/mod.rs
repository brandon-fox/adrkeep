//! Governance audit engine for the rules in `builtin_rule_catalog`. `ADR013` runs only with a
//! base ref, and configuration can turn the `ADR011` citation scan off.
//!
//! # Execution Pipeline
//!
//! 1. Optional auto-fix pass (`AuditOptions::fix`): calls [`crate::lifecycle::sync_filenames`] to resolve `ADR002` slug drift.
//! 2. Discovers and parses all ADRs under `<records_dir>` (converting any `ADR003` parse failures directly into findings).
//! 3. Evaluates cross-record rules (`ADR001` duplicate IDs, `ADR009` supersession links/DAG cycles).
//! 4. Evaluates per-record rules (`ADR002`, `ADR004`, `ADR005`, `ADR006`, `ADR007`, `ADR008`), applying
//!    `strict_after_id` / `strict_after_date` grandfathering watermarks.
//! 5. Walks non-ignored repository files via `ignore` to check `affects:` globs (`ADR010`) and
//!    in-code `ADR-NNNN` comments (`ADR011`), skipped under `AuditMode::CompatPyadr`.

mod accepted_edits;
pub mod repo_scan;
pub mod reporters;
pub mod rules;
pub(crate) mod template_rules;

use std::fs;
use std::path::Path;

use crate::dates::{self, Date};

use crate::config::ResolvedConfig;
use crate::lifecycle::{rel_path, sync_filenames, LifecycleError};
use crate::models::{AuditFinding, AuditMode, AuditReport, AuditSeverity};
use crate::parser::{discover_adr_files, parse_adr_file};

use repo_scan::scan_repo_globs_and_citations;
use rules::{
    check_adr002, check_adr006, check_duplicate_ids, check_index_drift,
    check_record_archetype_placeholders_and_dates, check_superseded_has_successor,
    check_supersession_links, ParsedAuditDoc,
};
use template_rules::{
    check_adr014, check_adr015, check_template_in_force, live_template, template_history,
};

/// Rules whose finding can come from a change in some other file: duplicate IDs, supersession
/// links, dead globs, citations of a missing record, the index, edited accepted records, and the
/// template decision.
const CROSS_FILE_RULES: [&str; 7] = [
    "ADR001", "ADR009", "ADR010", "ADR011", "ADR012", "ADR013", "ADR014",
];

/// Drops findings about files that did not change since `base` and returns how many. A changed
/// config or template can break any record, so then nothing is dropped.
fn keep_changed(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    base: &str,
    findings: &mut Vec<AuditFinding>,
) -> Result<usize, LifecycleError> {
    let changed = crate::git::GitClient::new(repo_root).diff_changed_paths(base)?;
    let local_templates = Path::new(&cfg.records_dir).join(".templates");
    let sets_rules = |path: &String| {
        matches!(path.as_str(), ".adr" | ".adr.toml" | "pyproject.toml")
            || Path::new(path).starts_with(&local_templates)
            || cfg
                .template_pack_dir
                .as_ref()
                .is_some_and(|dir| Path::new(path).starts_with(dir))
    };
    if changed.iter().any(sets_rules) {
        return Ok(0);
    }
    let before = findings.len();
    findings.retain(|f| {
        CROSS_FILE_RULES.contains(&f.rule_id.as_str()) || changed.contains(&f.file_path)
    });
    Ok(before - findings.len())
}

/// Options configuring an [`run_audit`] pass.
#[derive(Debug, Clone)]
pub struct AuditOptions {
    /// Also run the `ADR006` draft blocker when `mode` would not (pyadr's `--no-proposed`).
    pub no_proposed: bool,
    /// Execution mode (`Full`, `PreMerge`, or `CompatPyadr`).
    pub mode: AuditMode,
    /// When `true`, repairs `ADR002` filename/title-slug drift before auditing.
    pub fix: bool,
    /// Optional clock override for deterministic `ADR007`/`ADR008` unit testing.
    pub today: Option<Date>,
    /// Git ref whose merge-base with `HEAD` is the baseline for `ADR013` accepted-record edits.
    pub base: Option<String>,
    /// Leave out findings about files that did not change since `base`, except those of
    /// `CROSS_FILE_RULES`.
    pub changed_only: bool,
}

impl Default for AuditOptions {
    fn default() -> Self {
        Self {
            no_proposed: false,
            mode: AuditMode::Full,
            fix: false,
            today: None,
            base: None,
            changed_only: false,
        }
    }
}

/// Audits all ADR records and (unless `CompatPyadr`) repository source files against the built-in rules.
///
/// Grandfathered findings stay in `AuditReport::findings` with `is_grandfathered = true`
/// for transparency while being excluded from `error_count` and `warning_count`.
pub fn run_audit(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    opts: &AuditOptions,
) -> Result<AuditReport, LifecycleError> {
    let records_dir = repo_root.join(&cfg.records_dir);
    // A missing records dir would audit zero records and pass; pyadr does the same, so only
    // `--compat-pyadr` keeps that behaviour (an existing but empty directory always passes).
    if opts.mode != AuditMode::CompatPyadr && !records_dir.is_dir() {
        return Err(LifecycleError::RecordsDirMissing {
            path: cfg.records_dir.clone(),
        });
    }
    let mut fixed_files = Vec::new();
    if opts.fix {
        let sync_rep = sync_filenames(repo_root, cfg)?;
        fixed_files = sync_rep.affected_files;
    }

    let paths = discover_adr_files(&records_dir).map_err(|source| LifecycleError::Io {
        path: records_dir.display().to_string(),
        source,
    })?;

    let mut docs = Vec::new();
    let mut findings = Vec::new();
    for path in paths {
        let rel = rel_path(repo_root, &path);
        let raw = fs::read_to_string(&path).map_err(|source| LifecycleError::Io {
            path: rel.clone(),
            source,
        })?;
        match parse_adr_file(repo_root, &path) {
            Ok(rec) => docs.push(ParsedAuditDoc::from_raw(rec, raw)),
            Err(err) => {
                let diag = err.to_diagnostic();
                findings.push(AuditFinding {
                    rule_id: diag.code,
                    severity: diag.severity,
                    file_path: diag.file_path.unwrap_or(rel),
                    adr_id: None,
                    line_start: diag.line_start.unwrap_or(1).max(1),
                    line_end: diag.line_end.unwrap_or(1).max(1),
                    is_grandfathered: false,
                    message: diag.message,
                    remediation_hint: diag
                        .remediation_hint
                        .unwrap_or_else(|| "Fix ADR formatting error.".to_string()),
                });
            }
        }
    }

    let parse_failures = findings.len();
    let today = opts.today.unwrap_or_else(dates::today);
    let is_compat = opts.mode == AuditMode::CompatPyadr;
    let is_pre_merge = opts.mode == AuditMode::PreMerge;

    check_duplicate_ids(&docs, &mut findings);
    let history = template_history(&docs);
    if !is_compat {
        check_adr014(repo_root, cfg, &docs, &mut findings);
    }
    check_supersession_links(&docs, &mut findings);
    if !is_compat {
        check_superseded_has_successor(&docs, &mut findings);
        // A record that failed to parse would read as drift; ADR003 already reports it.
        if parse_failures == 0 {
            check_index_drift(repo_root, &records_dir, &docs, &mut findings);
        }
        if let Some(base) = opts.base.as_deref() {
            let git = crate::git::GitClient::new(repo_root);
            accepted_edits::check_accepted_edits(
                &git,
                &cfg.records_dir,
                base,
                &docs,
                &mut findings,
            )?;
        }
    }

    for doc in &docs {
        check_adr002(doc, cfg, !is_compat, &mut findings);
        if is_pre_merge || opts.no_proposed {
            check_adr006(doc, &mut findings);
        }
        if !is_compat {
            check_record_archetype_placeholders_and_dates(
                repo_root,
                cfg,
                doc,
                today,
                &mut findings,
            );
            check_template_in_force(
                repo_root,
                cfg,
                doc,
                &history,
                rules::is_record_grandfathered(&doc.record, cfg),
                &mut findings,
            );
            check_adr015(repo_root, cfg, doc, &mut findings);
        }
    }

    let scanned_source_files = if is_compat {
        0
    } else {
        let scan = scan_repo_globs_and_citations(repo_root, cfg, &docs);
        findings.extend(scan.findings);
        scan.scanned_source_files
    };

    let unchanged_count = match opts.base.as_deref() {
        Some(base) if opts.changed_only => Some(keep_changed(repo_root, cfg, base, &mut findings)?),
        _ => None,
    };

    findings.sort_by(|a, b| {
        a.file_path
            .cmp(&b.file_path)
            .then(a.line_start.cmp(&b.line_start))
            .then(a.rule_id.cmp(&b.rule_id))
    });

    // Grandfathered findings are recorded for audit visibility but never fail CI gates.
    let error_count = findings
        .iter()
        .filter(|f| !f.is_grandfathered && f.severity == AuditSeverity::Error)
        .count();
    let warning_count = findings
        .iter()
        .filter(|f| !f.is_grandfathered && f.severity == AuditSeverity::Warning)
        .count();
    let grandfathered_count = findings.iter().filter(|f| f.is_grandfathered).count();

    Ok(AuditReport {
        mode: opts.mode,
        records_dir: cfg.records_dir.clone(),
        checked_records: docs.len(),
        scanned_source_files,
        error_count,
        warning_count,
        grandfathered_count,
        unchanged_count,
        fixed_files,
        template_decision: live_template(&docs),
        findings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::reporters::{render_audit_github, render_audit_sarif};
    use std::collections::BTreeMap;
    use tempfile::TempDir;

    #[test]
    fn grandfathering_suppresses_old_ids_and_dates_while_flagging_new_records() {
        let dir = TempDir::new().expect("tempdir");
        fs::write(
            dir.path().join(".adr.toml"),
            "records_dir = \"docs/adr\"\n[audit]\nenforce_strict_after_id = 45\n",
        )
        .expect("write .adr.toml");
        let adr_dir = dir.path().join("docs/adr");
        fs::create_dir_all(&adr_dir).expect("mkdir");
        fs::write(
            adr_dir.join("0010-old-legacy.md"),
            "# Old Legacy\n\n* Status: accepted\n* Date: 2022-01-01\n\n## Notes\n\nTBD item.\n",
        )
        .expect("write 0010");
        fs::write(
            adr_dir.join("0046-new-decision.md"),
            "---\nstatus: accepted\ndate: 2026-12-11\n---\n\n# New Decision\n\n## Context\n\nCtx.\n\n## Decision\n\nTBD here.\n\n## Consequences\n\nConseq.\n",
        )
        .expect("write 0046");

        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        let report = run_audit(dir.path(), &cfg, &AuditOptions::default()).expect("audit");

        assert!(report.grandfathered_count >= 1);
        assert!(report
            .findings
            .iter()
            .any(|f| f.adr_id.as_deref() == Some("0046")
                && f.rule_id == "ADR005"
                && !f.is_grandfathered));
        assert!(!report
            .findings
            .iter()
            .any(|f| f.adr_id.as_deref() == Some("0010")
                && !f.is_grandfathered
                && f.severity == AuditSeverity::Error));
    }

    #[test]
    fn enforces_ttl_expiry_dead_globs_stale_code_citations_and_reporters() {
        let dir = TempDir::new().expect("tempdir");
        let adr_dir = dir.path().join("docs/adr");
        fs::create_dir_all(dir.path().join("src")).expect("mkdir src");
        fs::create_dir_all(&adr_dir).expect("mkdir adr");

        fs::write(
            adr_dir.join("0001-superseded-cache.md"),
            "---\nstatus: superseded\ndate: 2025-01-01\nsuperseded_by: \"0002\"\n---\n\n# Superseded Cache\n\n## Context\n\nC.\n\n## Decision\n\nD.\n\n## Consequences\n\nQ.\n",
        )
        .expect("write 0001");
        fs::write(
            adr_dir.join("0002-new-cache.md"),
            "---\nstatus: accepted\ndate: 2026-01-01\nsupersedes:\n  - \"0001\"\naffects:\n  - \"missing/path/**\"\n---\n\n# New Cache\n\n## Context\n\nC.\n\n## Decision\n\nD.\n\n## Consequences\n\nQ.\n",
        )
        .expect("write 0002");
        fs::write(
            adr_dir.join("0003-expired-waiver.md"),
            "---\nstatus: accepted\ndate: 2025-01-01\narchetype: security-waiver\nreview_after: 2025-03-01\nowners:\n  - \"@sec\"\n---\n\n# Expired Waiver\n\n## Context\n\nC.\n\n## Decision\n\nD.\n\n## Consequences\n\nQ.\n",
        )
        .expect("write 0003");
        fs::write(
            dir.path().join("src/app.rs"),
            "// Per ADR-0001 keep local LRU\npub fn run() {}\n",
        )
        .expect("write src/app.rs");

        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        let report = run_audit(
            dir.path(),
            &cfg,
            &AuditOptions {
                today: Some(jiff::civil::date(2026, 12, 11)),
                ..Default::default()
            },
        )
        .expect("audit");

        let rules: Vec<&str> = report.findings.iter().map(|f| f.rule_id.as_str()).collect();
        for expected in ["ADR004", "ADR008", "ADR010", "ADR011"] {
            assert!(rules.contains(&expected), "missing {expected} in {rules:?}");
        }

        let sarif = render_audit_sarif(&report);
        assert_eq!(sarif["version"], "2.1.0");
        assert_eq!(
            sarif["runs"][0]["tool"]["driver"]["rules"]
                .as_array()
                .unwrap()
                .len(),
            15
        );

        let gh = render_audit_github(&report);
        assert!(gh.contains("::error"));
        assert!(gh.contains("::warning"));
    }

    #[test]
    fn audits_200_adrs_quickly_under_full_rule_set() {
        let dir = TempDir::new().expect("tempdir");
        let adr_dir = dir.path().join("docs/adr");
        fs::create_dir_all(&adr_dir).expect("mkdir");
        for i in 1..=200 {
            let body = format!(
                "---\nstatus: accepted\ndate: 2026-06-01\n---\n\n# Decision {i}\n\n## Context\n\nCtx {i}.\n\n## Decision\n\nDec {i}.\n\n## Consequences\n\nCon {i}.\n"
            );
            fs::write(adr_dir.join(format!("{i:04}-decision-{i}.md")), body).expect("write adr");
        }
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        let report = run_audit(dir.path(), &cfg, &AuditOptions::default()).expect("audit");
        assert_eq!(report.checked_records, 200);
        assert_eq!(report.error_count, 0);
    }
}

#[cfg(test)]
mod rule_scenarios {
    use super::*;
    use crate::models::AuditSeverity;
    use std::collections::BTreeMap;
    use tempfile::TempDir;

    fn adr(status: &str, extra: &str, title: &str) -> String {
        format!(
            "---\nstatus: {status}\ndate: 2026-01-01\n{extra}---\n\n# {title}\n\n## Context\n\nC.\n\n## Decision\n\nD.\n\n## Consequences\n\nQ.\n"
        )
    }

    fn audit(files: &[(&str, String)], cfg_toml: &str) -> AuditReport {
        let dir = TempDir::new().expect("tempdir");
        let adr_dir = dir.path().join("docs/adr");
        fs::create_dir_all(&adr_dir).expect("mkdir");
        for (name, body) in files {
            fs::write(adr_dir.join(name), body).expect("write");
        }
        fs::write(dir.path().join(".adr.toml"), cfg_toml).expect("cfg");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        run_audit(
            dir.path(),
            &cfg,
            &AuditOptions {
                today: Some(jiff::civil::date(2026, 12, 11)),
                mode: AuditMode::PreMerge,
                ..Default::default()
            },
        )
        .expect("audit")
    }

    fn has(report: &AuditReport, rule: &str, needle: &str) -> bool {
        report
            .findings
            .iter()
            .any(|f| f.rule_id == rule && f.message.contains(needle))
    }

    #[test]
    fn duplicate_ids_and_status_filename_mismatches() {
        let r = audit(
            &[
                ("0001-alpha.md", adr("accepted", "", "Alpha")),
                ("0001-beta.md", adr("accepted", "", "Beta")),
                ("0002-gamma.md", adr("proposed", "", "Gamma")),
                ("XXXX-delta.md", adr("accepted", "", "Delta")),
            ],
            "",
        );
        assert!(
            has(&r, "ADR001", "Duplicate numeric ADR ID '0001'"),
            "{r:#?}"
        );
        assert!(r
            .findings
            .iter()
            .filter(|f| f.rule_id == "ADR001")
            .all(|f| f.remediation_hint.contains("by hand")
                && f.remediation_hint.contains("citations")));
        assert!(has(&r, "ADR002", "still has 'proposed' status"));
        assert!(has(&r, "ADR002", "non-proposed status 'accepted'"));
    }

    #[test]
    fn accepted_record_edits_fail_only_with_a_base() {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .current_dir(root)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(args)
                .output()
                .expect("git")
                .status
                .success();
            assert!(ok, "git {args:?}");
        };
        let adr_dir = root.join("docs/adr");
        fs::create_dir_all(&adr_dir).expect("mkdir");
        let path = adr_dir.join("0001-alpha.md");
        fs::write(&path, adr("accepted", "", "Alpha")).expect("write");
        git(&["init", "-q", "-b", "main"]);
        git(&["add", "-A"]);
        git(&["commit", "-qm", "base"]);
        fs::write(
            &path,
            adr("accepted", "", "Alpha").replace("D.", "Changed."),
        )
        .expect("edit");
        let cfg = ResolvedConfig::load(root, &BTreeMap::new()).expect("cfg");
        let run = |base: Option<&str>| {
            run_audit(
                root,
                &cfg,
                &AuditOptions {
                    base: base.map(str::to_string),
                    ..Default::default()
                },
            )
        };
        let with_base = run(Some("main")).expect("audit");
        assert!(
            has(&with_base, "ADR013", "changed since main"),
            "{with_base:#?}"
        );
        assert!(!has(&run(None).expect("audit"), "ADR013", ""));
        let err = run(Some("no-such-ref")).expect_err("unknown base");
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn superseded_without_successor_is_adr009() {
        let r = audit(&[("0001-alpha.md", adr("superseded", "", "Alpha"))], "");
        assert!(has(&r, "ADR009", "names no successor"), "{r:#?}");
        let linked = audit(
            &[
                (
                    "0001-alpha.md",
                    adr("superseded", "superseded_by: '0002'\n", "Alpha"),
                ),
                (
                    "0002-beta.md",
                    adr("accepted", "supersedes: ['0001']\n", "Beta"),
                ),
            ],
            "",
        );
        assert!(!has(&linked, "ADR009", "names no successor"), "{linked:#?}");
    }

    #[test]
    fn broken_asymmetric_and_invalid_supersession_links() {
        let r = audit(
            &[
                (
                    "0001-old.md",
                    adr("superseded", "superseded_by: \"0002\"\n", "Old"),
                ),
                ("0002-new.md", adr("rejected", "", "New")),
                (
                    "0003-dangling.md",
                    adr(
                        "superseded",
                        "superseded_by: \"0099\"\nsupersedes:\n  - \"0098\"\n",
                        "Dangling",
                    ),
                ),
            ],
            "",
        );
        assert!(has(&r, "ADR009", "Asymmetric supersession"), "{r:#?}");
        assert!(has(&r, "ADR009", "invalid status 'rejected'"));
        assert!(has(&r, "ADR009", "unknown ADR '0099'"));
        assert!(has(&r, "ADR009", "unknown ADR '0098'"));
    }

    #[test]
    fn supersession_cycles_are_reported() {
        let r = audit(
            &[
                (
                    "0001-a.md",
                    adr(
                        "superseded",
                        "superseded_by: \"0002\"\nsupersedes:\n  - \"0002\"\n",
                        "A",
                    ),
                ),
                (
                    "0002-b.md",
                    adr(
                        "superseded",
                        "superseded_by: \"0001\"\nsupersedes:\n  - \"0001\"\n",
                        "B",
                    ),
                ),
            ],
            "",
        );
        assert!(has(&r, "ADR009", "Cyclic supersession"), "{r:#?}");
    }

    #[test]
    fn unknown_archetype_and_strict_after_grandfathering() {
        let r = audit(
            &[
                ("0001-old.md", adr("accepted", "archetype: nope\n", "Old")),
                ("0002-new.md", adr("accepted", "archetype: nope\n", "New")),
            ],
            "[audit]\nenforce_strict_after_id = 1\n",
        );
        let unknown: Vec<_> = r
            .findings
            .iter()
            .filter(|f| f.rule_id == "ADR004" && f.message.contains("Unknown archetype"))
            .collect();
        assert_eq!(unknown.len(), 2, "{r:#?}");
        assert!(unknown.iter().any(|f| f.is_grandfathered));
        assert!(unknown.iter().any(|f| !f.is_grandfathered));

        let r = audit(
            &[("0001-old.md", adr("accepted", "archetype: nope\n", "Old"))],
            "[audit]\nenforce_strict_after_date = \"2026-06-01\"\n",
        );
        assert!(r.findings.iter().all(|f| f.is_grandfathered), "{r:#?}");
        assert_eq!(r.error_count, 0);
    }

    #[test]
    fn stale_drafts_and_expired_review_dates() {
        let r = audit(
            &[
                ("XXXX-stale.md", adr("proposed", "", "Stale")),
                (
                    "0001-review.md",
                    adr("accepted", "review_after: 2026-06-01\n", "Review"),
                ),
            ],
            "[audit]\nmax_proposed_age_days = 30\n",
        );
        assert!(has(&r, "ADR007", "open"), "{r:#?}");
        assert!(r
            .findings
            .iter()
            .any(|f| f.rule_id == "ADR008" && f.severity == AuditSeverity::Warning));
        assert!(has(&r, "ADR006", ""));
    }

    #[test]
    fn sequential_strategy_allows_numbered_proposed_but_pre_merge_blocks_it() {
        let r = audit(
            &[("0001-seq-one.md", adr("proposed", "", "Seq One"))],
            "id_strategy = \"sequential\"\n",
        );
        assert!(!has(&r, "ADR002", "still has 'proposed' status"), "{r:#?}");
        assert!(has(&r, "ADR006", ""));
    }

    #[test]
    fn missing_records_dir_fails_except_in_pyadr_compat_mode() {
        let dir = TempDir::new().expect("tempdir");
        let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).expect("cfg");
        for mode in [AuditMode::Full, AuditMode::PreMerge] {
            let opts = AuditOptions {
                mode,
                ..Default::default()
            };
            let err = run_audit(dir.path(), &cfg, &opts).expect_err("missing dir must fail");
            assert_eq!(err.exit_code(), 2);
            assert_eq!(err.to_diagnostic().code, "CONFIG_ERROR");
        }
        let compat = AuditOptions {
            mode: AuditMode::CompatPyadr,
            ..Default::default()
        };
        assert_eq!(
            run_audit(dir.path(), &cfg, &compat)
                .expect("compat")
                .checked_records,
            0
        );
    }

    const TEMPLATE_DEFAULT: &str =
        "archetype: template-decision\ndecides: template\ntemplate: default\n";
    const CFG: &str = "records_dir = \"docs/adr\"\n";

    #[test]
    fn a_proposed_or_rejected_template_decision_alone_changes_nothing() {
        for status in ["proposed", "rejected"] {
            let report = audit(
                &[(
                    "0001-use-default.md",
                    adr(status, TEMPLATE_DEFAULT, "Use default"),
                )],
                CFG,
            );
            assert!(
                !has(&report, "ADR014", ""),
                "{status}: {:?}",
                report.findings
            );
        }
    }

    #[test]
    fn adr015_skips_format_v1_and_honors_grandfathering() {
        let v1 = "# Old\n\n* Status: accepted\n* Date: 2022-01-01\n\n## Context and Problem Statement\n\n## Decision Outcome\n\n";
        let report = audit(&[("0003-old.md", v1.to_string())], CFG);
        assert!(!has(&report, "ADR015", ""), "{:?}", report.findings);

        let empty = "---\nstatus: accepted\ndate: 2026-01-01\n---\n\n# Empty\n\n## Context\n\nC.\n\n## Decision\n\n---\n\n## Consequences\n\nQ.\n";
        let strict = audit(&[("0020-empty.md", empty.to_string())], CFG);
        assert!(has(&strict, "ADR015", "Decision"), "{:?}", strict.findings);
        let old = audit(
            &[("0005-empty.md", empty.to_string())],
            "records_dir = \"docs/adr\"\n[audit]\nenforce_strict_after_id = 10\n",
        );
        assert!(has(&old, "ADR015", "Decision"));
        assert_eq!(old.error_count, 0, "grandfathered findings never fail");
    }

    #[test]
    fn special_purpose_archetypes_keep_their_own_schema() {
        let waiver = adr(
            "accepted",
            "archetype: security-waiver\nowners:\n  - \"@sec\"\nreview_after: 2026-03-01\n",
            "Waive TLS",
        );
        let report = audit(
            &[
                (
                    "0001-use-default.md",
                    adr("accepted", TEMPLATE_DEFAULT, "Use default"),
                ),
                ("0002-waive-tls.md", waiver),
            ],
            CFG,
        );
        assert!(
            !has(&report, "ADR004", "template decision"),
            "{:?}",
            report.findings
        );
    }

    #[test]
    fn a_custom_general_archetype_must_follow_the_template_in_force() {
        let report = audit(
            &[
                (
                    "0001-use-default.md",
                    adr("accepted", TEMPLATE_DEFAULT, "Use default"),
                ),
                (
                    "0002-rfc.md",
                    adr("accepted", "archetype: rfc-lite\n", "An RFC"),
                ),
            ],
            CFG,
        );
        assert!(
            has(&report, "ADR004", "template decision"),
            "{:?}",
            report.findings
        );
    }

    #[test]
    fn default_prose_fails_when_accepted_but_not_in_a_draft() {
        let prose = |status: &str| {
            format!(
                "---\nstatus: {status}\ndate: 2026-01-01\n---\n\n# Prose\n\n## Context\n\nDescribe the architectural forces and problem context.\n\n## Decision\n\nD.\n\n## Consequences\n\nQ.\n"
            )
        };
        let accepted = audit(&[("0002-prose.md", prose("accepted"))], CFG);
        assert!(has(
            &accepted,
            "ADR005",
            "Describe the architectural forces"
        ));
        let draft = audit(&[("XXXX-prose.md", prose("proposed"))], CFG);
        assert!(!has(&draft, "ADR005", "Describe the architectural forces"));
    }
}
