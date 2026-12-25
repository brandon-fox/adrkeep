//! Deterministic `index.md` generator (`adr index` / `pyadr toc`).
//!
//! Groups records across all five lifecycle states (`Accepted`, `Proposed`,
//! `Superseded`, `Deprecated`, `Rejected`)—fixing upstream `pyadr` issues with
//! `proposed` drafts—and optionally embeds a Mermaid supersession lineage graph.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::lineage::LineageGraph;
use crate::models::{AdrRecord, AdrStatus};
use crate::parser::{discover_adr_files, parse_adr_file};

use super::{atomic_write_rel, LifecycleError};

fn index_group_sections() -> &'static [(AdrStatus, &'static str, bool)] {
    &[
        (AdrStatus::Accepted, "Accepted Records", true),
        (AdrStatus::Proposed, "Proposed Records", false),
        (AdrStatus::Superseded, "Superseded Records", false),
        (AdrStatus::Deprecated, "Deprecated Records", false),
        (AdrStatus::Rejected, "Rejected Records", false),
    ]
}

/// Largest diagram the index embeds. Mermaid refuses text over `maxTextSize` (default 50,000)
/// and, in releases still bundled by many renderers, more than 500 edges.
pub const MERMAID_MAX_EDGES: usize = 500;
/// See [`MERMAID_MAX_EDGES`].
pub const MERMAID_MAX_CHARS: usize = 50_000;
/// Left in `index.md` when the graph is omitted, so a later refresh keeps the `--mermaid` opt-in.
const MERMAID_OMITTED_MARKER: &str = "<!-- adrkeep:mermaid-omitted -->";

/// Counts only the edges Mermaid draws: links to an ID with no record are left out of the
/// diagram, so they must not push a small graph over the limit.
fn drawn_edges(graph: &LineageGraph) -> usize {
    let known: BTreeSet<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
    graph
        .edges
        .iter()
        .filter(|e| known.contains(e.from.as_str()) && known.contains(e.to.as_str()))
        .count()
}

fn within_limits(graph: &LineageGraph, text: String) -> Option<String> {
    (drawn_edges(graph) <= MERMAID_MAX_EDGES && text.len() <= MERMAID_MAX_CHARS).then_some(text)
}

/// Picks the widest graph that renders, in order: everything; decisions with a link; the same
/// labelled by ID only; links from active (accepted or proposed) decisions, labelled by ID.
/// `None` when even that is too large.
fn scoped_mermaid(records: &[AdrRecord]) -> Option<(String, Option<&'static str>)> {
    const LINKED: &str = "Graph limited to decisions with a supersedes or relates to link.";
    const ACTIVE: &str = "Graph limited to links from accepted and proposed decisions.";
    let full = LineageGraph::from_records(records);
    if let Some(text) = within_limits(&full, full.to_mermaid()) {
        return Some((text, None));
    }
    let linked = full.restrict(|_| true);
    if let Some(text) = within_limits(&linked, linked.to_mermaid()) {
        return Some((text, Some(LINKED)));
    }
    if let Some(text) = within_limits(&linked, linked.to_mermaid_ids_only()) {
        return Some((text, Some(LINKED)));
    }
    let active_ids: BTreeSet<&str> = full
        .nodes
        .iter()
        .filter(|n| matches!(n.status, AdrStatus::Accepted | AdrStatus::Proposed))
        .map(|n| n.id.as_str())
        .collect();
    let active = full.restrict(|e| active_ids.contains(e.from.as_str()));
    within_limits(&active, active.to_mermaid_ids_only()).map(|text| (text, Some(ACTIVE)))
}

fn append_mermaid_graph(out: &mut String, records: &[AdrRecord]) {
    match scoped_mermaid(records) {
        Some((text, note)) => {
            out.push_str("```mermaid\n");
            out.push_str(&text);
            out.push_str("```\n\n");
            if let Some(note) = note {
                let _ = writeln!(
                    out,
                    "_{note} Run `adrkeep graph <ID>` for one decision or `adrkeep graph --json` for the full graph._\n"
                );
            }
        }
        None => {
            let _ = writeln!(
                out,
                "{MERMAID_OMITTED_MARKER}\n_Lineage graph omitted: it is larger than Mermaid renderers draw. Run `adrkeep graph <ID>` for one decision or `adrkeep graph --json` for the full graph._\n"
            );
        }
    }
}

fn format_record_bullet(rec: &AdrRecord) -> String {
    let prefix = rec.numeric_id.as_deref().unwrap_or("XXXX");
    let filename = Path::new(&rec.file_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&rec.file_path);

    let mut suffix = rec.frontmatter.date.clone();
    if let Some(ref sup) = rec.frontmatter.superseded_by {
        let _ = write!(&mut suffix, ", superseded by {sup}");
    }
    if let Some(ref reason) = rec.frontmatter.deprecation_reason {
        if !reason.trim().is_empty() {
            let _ = write!(&mut suffix, ", reason: {}", reason.trim());
        }
    }
    format!("- [{prefix} - {}]({filename}) ({suffix})", rec.title)
}

/// Renders Markdown index content sorted deterministically by numeric ID (`XXXX` drafts last).
pub fn render_index_markdown(records: &[AdrRecord], include_mermaid: bool) -> String {
    let mut sorted: Vec<&AdrRecord> = records.iter().collect();
    sorted.sort_by(|a, b| {
        let key_a = (
            a.numeric_id.as_deref().unwrap_or("XXXX"),
            a.slug.as_str(),
            a.file_path.as_str(),
        );
        let key_b = (
            b.numeric_id.as_deref().unwrap_or("XXXX"),
            b.slug.as_str(),
            b.file_path.as_str(),
        );
        key_a.cmp(&key_b)
    });

    let mut out = String::from("# Architecture Decision Records\n\n");
    if include_mermaid && !sorted.is_empty() {
        append_mermaid_graph(&mut out, records);
    }

    for &(status, heading, always_emit) in index_group_sections() {
        let items: Vec<&AdrRecord> = sorted
            .iter()
            .copied()
            .filter(|r| r.frontmatter.status == status)
            .collect();
        if items.is_empty() && !always_emit {
            continue;
        }
        let _ = writeln!(&mut out, "## {heading}\n");
        if items.is_empty() {
            out.push_str("- _None._\n\n");
        } else {
            for rec in items {
                let _ = writeln!(&mut out, "{}", format_record_bullet(rec));
            }
            out.push('\n');
        }
    }

    // Each section ends with a blank separator line; the file itself ends with exactly one newline.
    out.truncate(out.trim_end_matches('\n').len());
    out.push('\n');
    out
}

/// Discovers, parses, and atomically writes `<records_dir>/index.md`.
pub fn write_index_file(
    repo_root: &Path,
    records_dir: &Path,
    include_mermaid: bool,
) -> Result<String, LifecycleError> {
    let paths = discover_adr_files(records_dir).map_err(|source| LifecycleError::Io {
        path: records_dir.display().to_string(),
        source,
    })?;
    let mut records = Vec::with_capacity(paths.len());
    for path in paths {
        records.push(parse_adr_file(repo_root, &path)?);
    }
    let rendered = render_index_markdown(&records, include_mermaid);
    let index_path = records_dir.join("index.md");
    atomic_write_rel(repo_root, &index_path, &rendered)
}

/// Re-renders `<records_dir>/index.md` after lifecycle edits if it already exists,
/// preserving whether the repository opted into a Mermaid lineage diagram.
pub fn refresh_existing_index_if_present(
    repo_root: &Path,
    records_dir: &Path,
) -> Result<Option<String>, LifecycleError> {
    let index_path = records_dir.join("index.md");
    if !index_path.is_file() {
        return Ok(None);
    }
    let include_mermaid = fs::read_to_string(&index_path)
        .map(|s| s.contains("```mermaid") || s.contains(MERMAID_OMITTED_MARKER))
        .unwrap_or(false);
    let rel = write_index_file(repo_root, records_dir, include_mermaid)?;
    Ok(Some(rel))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AdrFrontmatter, FormatVersion};

    fn make_rec(
        id: Option<&str>,
        status: AdrStatus,
        title: &str,
        sup_by: Option<&str>,
    ) -> AdrRecord {
        let slug = crate::slug::slugify(title);
        let prefix = id.unwrap_or("XXXX");
        AdrRecord {
            adr_uid: format!("docs/adr/{prefix}-{slug}.md"),
            numeric_id: id.map(ToString::to_string),
            is_draft_xxxx: id.is_none(),
            slug: slug.clone(),
            file_path: format!("docs/adr/{prefix}-{slug}.md"),
            format_version: FormatVersion::V2Frontmatter,
            title: title.to_string(),
            frontmatter: AdrFrontmatter {
                status,
                date: "2026-02-01".to_string(),
                archetype: "default".to_string(),
                owners: Vec::new(),
                deciders: Vec::new(),
                tags: Vec::new(),
                affects: Vec::new(),
                review_after: None,
                supersedes: if id == Some("0002") {
                    vec!["0001".to_string()]
                } else {
                    Vec::new()
                },
                superseded_by: sup_by.map(ToString::to_string),
                relates_to: Vec::new(),
                amends: Vec::new(),
                deprecation_reason: None,
                decides: None,
                template: None,
            },
            sections: Vec::new(),
            links: Vec::new(),
            content_sha256: "0".repeat(64),
        }
    }

    #[test]
    fn renders_all_status_groups_and_mermaid_lineage() {
        let recs = vec![
            make_rec(
                Some("0001"),
                AdrStatus::Superseded,
                "Old Retry",
                Some("0002"),
            ),
            make_rec(Some("0002"), AdrStatus::Accepted, "Async Backoff", None),
            make_rec(None, AdrStatus::Proposed, "New Draft", None),
        ];
        let md = render_index_markdown(&recs, true);
        assert!(md.contains("```mermaid"));
        assert!(md.contains("ADR_0002 -->|supersedes| ADR_0001"));
        assert!(md.contains("## Accepted Records"));
        assert!(md.contains("## Proposed Records"));
        assert!(md.contains("## Superseded Records"));
        assert!(md.contains("[0001 - Old Retry]"));
    }

    fn numbered(n: usize, status: AdrStatus) -> AdrRecord {
        let id = format!("{n:04}");
        let mut r = make_rec(
            Some(&id),
            status,
            &format!("Decision number {n} with a long descriptive title"),
            None,
        );
        r.frontmatter.supersedes.clear();
        r
    }

    fn supersede(records: &mut [AdrRecord], new: usize, old: usize) {
        records[new]
            .frontmatter
            .supersedes
            .push(format!("{old:04}"));
    }

    #[test]
    fn dangling_links_do_not_count_toward_the_edge_limit() {
        let mut recs: Vec<AdrRecord> = (0..3).map(|n| numbered(n, AdrStatus::Accepted)).collect();
        recs[2].frontmatter.relates_to = (100..700).map(|n| format!("{n:04}")).collect();
        let md = render_index_markdown(&recs, true);
        assert!(md.contains("```mermaid"), "{md}");
        assert!(
            !md.contains("_Graph limited"),
            "small graph is drawn in full"
        );
    }

    #[test]
    fn large_graph_keeps_only_linked_decisions() {
        let mut recs: Vec<AdrRecord> = (0..900).map(|n| numbered(n, AdrStatus::Accepted)).collect();
        recs[1].frontmatter.status = AdrStatus::Superseded;
        supersede(&mut recs, 2, 1);
        let md = render_index_markdown(&recs, true);
        assert!(md.contains("ADR_0002 -->|supersedes| ADR_0001"));
        assert!(!md.contains("ADR_0500["), "isolated nodes dropped");
        assert!(md.contains("_Graph limited to decisions with a supersedes or relates to link."));
    }

    #[test]
    fn larger_graph_keeps_links_from_active_decisions() {
        let mut recs: Vec<AdrRecord> = (0..1300)
            .map(|n| numbered(n, AdrStatus::Superseded))
            .collect();
        for n in 0..600 {
            supersede(&mut recs, 2 * n + 1, 2 * n);
        }
        recs[1201].frontmatter.status = AdrStatus::Accepted;
        supersede(&mut recs, 1201, 1200);
        let md = render_index_markdown(&recs, true);
        assert!(md.contains("ADR_1201 -->|supersedes| ADR_1200"));
        assert!(!md.contains("ADR_0001 -->"));
        assert!(md.contains("_Graph limited to links from accepted and proposed decisions."));
    }

    #[test]
    fn oversized_graph_is_omitted_and_refresh_keeps_the_opt_in() {
        let mut recs: Vec<AdrRecord> = (0..1300)
            .map(|n| numbered(n, AdrStatus::Accepted))
            .collect();
        for n in 0..600 {
            supersede(&mut recs, 2 * n + 1, 2 * n);
        }
        let md = render_index_markdown(&recs, true);
        assert!(!md.contains("```mermaid"));
        assert!(md.contains(MERMAID_OMITTED_MARKER));
        assert!(md.contains("adrkeep graph --json"));

        let dir = tempfile::TempDir::new().expect("tempdir");
        let records_dir = dir.path().join("docs/adr");
        std::fs::create_dir_all(&records_dir).expect("mkdir");
        std::fs::write(records_dir.join("index.md"), &md).expect("seed index");
        std::fs::write(
            records_dir.join("0001-a.md"),
            "---\nstatus: accepted\ndate: 2026-01-01\n---\n\n# A\n",
        )
        .expect("write adr");
        refresh_existing_index_if_present(dir.path(), &records_dir).expect("refresh");
        let refreshed = std::fs::read_to_string(records_dir.join("index.md")).expect("read");
        assert!(refreshed.contains("```mermaid"), "{refreshed}");
    }

    #[test]
    fn ends_with_exactly_one_newline() {
        let recs = vec![make_rec(Some("0001"), AdrStatus::Accepted, "Only", None)];
        for include_mermaid in [false, true] {
            let md = render_index_markdown(&recs, include_mermaid);
            assert!(md.ends_with('\n') && !md.ends_with("\n\n"), "{md:?}");
        }
        let empty = render_index_markdown(&[], false);
        assert!(empty.ends_with("- _None._\n") && !empty.ends_with("\n\n"));
    }
}
