//! Decision lineage graph (`adrkeep graph`, `index --mermaid`): records as nodes, declared
//! `supersedes` / `superseded_by` / `amends` / `relates_to` links as edges.
//!
//! adrkeep emits the graph as data and as plain Mermaid text; GitHub, MkDocs and Backstage
//! render it. Supersession edges point from successor to predecessor (`0002 supersedes 0001`),
//! merging both sides of the link so a one-sided edit still shows.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use crate::config::ResolvedConfig;
use crate::lifecycle::{ensure_unique_ids, LifecycleError};
use crate::models::{AdrRecord, AdrStatus};
use crate::parser::{discover_adr_files, parse_adr_file};

/// Kind of a declared link between two decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeRelation {
    /// `from` replaces `to`.
    Supersedes,
    /// `from` declares `to` as related (Format v2 `relates_to`).
    RelatesTo,
    /// `from` changes part of `to`, which stays in force (`amends`).
    Amends,
}

/// One decision in the graph (`schemas/graph.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GraphNode {
    /// Four-digit ID, or the slug of an unnumbered draft.
    pub id: String,
    pub title: String,
    pub status: AdrStatus,
    pub date: String,
    /// Repository-relative path to the record.
    pub path: String,
}

/// One declared link. `to` may name an ID with no record; `adrkeep audit` reports those (`ADR009`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    pub relation: EdgeRelation,
}

/// Decision lineage graph, sorted by ID and edge for deterministic output.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LineageGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

fn is_short_number(s: &str) -> bool {
    !s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit())
}

/// Normalizes `ADR-0002`, `2` and `0002` to `0002`. Anything else, such as a draft's
/// `XXXX-<slug>` ID, is returned trimmed and otherwise unchanged.
pub fn normalize_id(raw: &str) -> String {
    let trimmed = raw.trim();
    let bare = trimmed
        .strip_prefix("ADR-")
        .or_else(|| trimmed.strip_prefix("adr-"))
        .filter(|rest| is_short_number(rest))
        .unwrap_or(trimmed);
    if is_short_number(bare) {
        format!("{bare:0>4}")
    } else {
        bare.to_string()
    }
}

/// Graph ID of a record: its numeric ID, or `XXXX-<slug>` (its file stem) while it is an
/// unnumbered draft, so a draft can never share an ID with a numbered record.
pub fn record_id(rec: &AdrRecord) -> String {
    rec.numeric_id
        .clone()
        .unwrap_or_else(|| format!("XXXX-{}", rec.slug))
}

impl LineageGraph {
    /// Projects records into nodes and their declared links into deduplicated edges.
    pub fn from_records(records: &[AdrRecord]) -> Self {
        let mut nodes: Vec<GraphNode> = records
            .iter()
            .map(|rec| GraphNode {
                id: record_id(rec),
                title: rec.title.clone(),
                status: rec.frontmatter.status,
                date: rec.frontmatter.date.clone(),
                path: rec.file_path.clone(),
            })
            .collect();
        nodes.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.path.cmp(&b.path)));

        let mut edges = BTreeSet::new();
        for rec in records {
            let id = record_id(rec);
            for old in &rec.frontmatter.supersedes {
                edges.insert(edge(&id, old, EdgeRelation::Supersedes));
            }
            if let Some(ref new) = rec.frontmatter.superseded_by {
                edges.insert(GraphEdge {
                    from: normalize_id(new),
                    to: id.clone(),
                    relation: EdgeRelation::Supersedes,
                });
            }
            for other in &rec.frontmatter.relates_to {
                edges.insert(edge(&id, other, EdgeRelation::RelatesTo));
            }
            for other in &rec.frontmatter.amends {
                edges.insert(edge(&id, other, EdgeRelation::Amends));
            }
        }
        edges.retain(|e| !e.from.is_empty() && !e.to.is_empty());
        Self {
            nodes,
            edges: edges.into_iter().collect(),
        }
    }

    /// Returns the node with `id`, if a record carries it.
    pub fn node(&self, id: &str) -> Option<&GraphNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// Follows `supersedes` edges forward from `id` to the decision that governs it now:
    /// the first non-superseded successor. Returns `None` when `id` is not superseded or the
    /// chain is broken or cyclic.
    pub fn governing_successor(&self, id: &str) -> Option<&GraphNode> {
        let mut visited = BTreeSet::from([id.to_string()]);
        let mut current = id.to_string();
        loop {
            let node = self.node(&current)?;
            if node.status != AdrStatus::Superseded {
                return (current != id).then_some(node);
            }
            let next = self
                .edges
                .iter()
                .filter(|e| e.relation == EdgeRelation::Supersedes && e.to == current)
                .map(|e| e.from.clone())
                .min()?;
            if !visited.insert(next.clone()) {
                return None;
            }
            current = next;
        }
    }

    /// Subgraph around `id`: its full supersession chain in both directions plus every
    /// decision linked to a node of that chain.
    pub fn neighbourhood(&self, id: &str) -> Self {
        let mut chain = BTreeSet::from([id.to_string()]);
        let mut queue = VecDeque::from([id.to_string()]);
        while let Some(cur) = queue.pop_front() {
            for e in self
                .edges
                .iter()
                .filter(|e| e.relation == EdgeRelation::Supersedes)
            {
                let other = if e.from == cur {
                    &e.to
                } else if e.to == cur {
                    &e.from
                } else {
                    continue;
                };
                if chain.insert(other.clone()) {
                    queue.push_back(other.clone());
                }
            }
        }
        let edges: Vec<GraphEdge> = self
            .edges
            .iter()
            .filter(|e| chain.contains(&e.from) || chain.contains(&e.to))
            .cloned()
            .collect();
        let keep: BTreeSet<&str> = edges
            .iter()
            .flat_map(|e| [e.from.as_str(), e.to.as_str()])
            .chain(std::iter::once(id))
            .collect();
        Self {
            nodes: self
                .nodes
                .iter()
                .filter(|n| keep.contains(n.id.as_str()))
                .cloned()
                .collect(),
            edges,
        }
    }

    /// Keeps only the drawable edges (both ends are records) that `keep` accepts, and the
    /// nodes they touch.
    pub fn restrict(&self, keep: impl Fn(&GraphEdge) -> bool) -> Self {
        let known: BTreeMap<&str, AdrStatus> = self
            .nodes
            .iter()
            .map(|n| (n.id.as_str(), n.status))
            .collect();
        let edges: Vec<GraphEdge> = self
            .edges
            .iter()
            .filter(|e| known.contains_key(e.from.as_str()) && known.contains_key(e.to.as_str()))
            .filter(|e| keep(e))
            .cloned()
            .collect();
        let touched: BTreeSet<&str> = edges
            .iter()
            .flat_map(|e| [e.from.as_str(), e.to.as_str()])
            .collect();
        Self {
            nodes: self
                .nodes
                .iter()
                .filter(|n| touched.contains(n.id.as_str()))
                .cloned()
                .collect(),
            edges,
        }
    }

    /// Renders a Mermaid flowchart: nodes styled by status, `supersedes` and `amends` solid,
    /// `relates_to` dashed. Links to files are left out: GitHub blocks Mermaid `click` lines.
    pub fn to_mermaid(&self) -> String {
        self.render_mermaid(true)
    }

    /// Like [`Self::to_mermaid`], but labels nodes with their ID only, which roughly halves the
    /// text of a large graph. Used by the index, whose list below the graph carries the titles.
    pub fn to_mermaid_ids_only(&self) -> String {
        self.render_mermaid(false)
    }

    fn render_mermaid(&self, titles: bool) -> String {
        let mut out = String::from("flowchart LR\n");
        let known: BTreeSet<&str> = self.nodes.iter().map(|n| n.id.as_str()).collect();
        let mut used = BTreeMap::new();
        for n in &self.nodes {
            let class = n.status.as_str();
            used.insert(class, ());
            let node = mermaid_node(&n.id);
            let _ = if titles {
                writeln!(
                    out,
                    "  {node}[\"{}: {}\"]:::{class}",
                    n.id,
                    sanitize_label(&n.title)
                )
            } else {
                writeln!(out, "  {node}[\"{}\"]:::{class}", n.id)
            };
        }
        for e in &self.edges {
            if !known.contains(e.from.as_str()) || !known.contains(e.to.as_str()) {
                // Dangling links are an audit finding (ADR009), not a node to invent.
                continue;
            }
            let arrow = match e.relation {
                EdgeRelation::Supersedes => "-->|supersedes|",
                EdgeRelation::RelatesTo => "-.->|relates to|",
                EdgeRelation::Amends => "-->|amends|",
            };
            let _ = writeln!(
                out,
                "  {} {arrow} {}",
                mermaid_node(&e.from),
                mermaid_node(&e.to)
            );
        }
        for class in used.keys() {
            let _ = writeln!(out, "  classDef {class} {}", class_style(class));
        }
        out
    }
}

fn edge(from: &str, to: &str, relation: EdgeRelation) -> GraphEdge {
    GraphEdge {
        from: from.to_string(),
        to: normalize_id(to),
        relation,
    }
}

/// Mermaid node identifier for a decision ID (`0002` -> `ADR_0002`). The encoding is
/// injective: letters and digits stay, `_` becomes `__`, and any other character becomes
/// `_<hex>_`, so two distinct IDs never share a node.
pub fn mermaid_node(id: &str) -> String {
    let mut out = String::from("ADR_");
    for c in id.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if c == '_' {
            out.push_str("__");
        } else {
            let _ = write!(out, "_{:x}_", u32::from(c));
        }
    }
    out
}

fn sanitize_label(title: &str) -> String {
    title
        .chars()
        .map(|c| match c {
            '"' => '\'',
            '\n' | '\r' | '\t' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect()
}

fn class_style(status: &str) -> &'static str {
    match status {
        "accepted" => "fill:#e6f4ea,stroke:#1e7e34",
        "proposed" => "fill:#fff8e1,stroke:#b58105,stroke-dasharray:4 2",
        "rejected" => "fill:#fdecea,stroke:#b02a37",
        _ => "fill:#f1f3f4,stroke:#6c757d,color:#495057",
    }
}

/// Loads every record under `records_dir` and builds the graph, failing closed with `ADR001`
/// when two records share an ID (an ID-keyed graph would merge them silently).
pub fn load_graph(repo_root: &Path, cfg: &ResolvedConfig) -> Result<LineageGraph, LifecycleError> {
    let records = load_records(repo_root, cfg)?;
    ensure_unique_ids(&records)?;
    Ok(LineageGraph::from_records(&records))
}

/// Like [`load_graph`], limited to the neighbourhood of one decision (`0002`, `2` or `ADR-0002`).
pub fn load_graph_around(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    focus: Option<&str>,
) -> Result<LineageGraph, LifecycleError> {
    let graph = load_graph(repo_root, cfg)?;
    let Some(raw) = focus else {
        return Ok(graph);
    };
    let id = normalize_id(raw);
    if graph.node(&id).is_none() {
        return Err(LifecycleError::InvalidInput {
            message: format!("No ADR with ID '{id}'."),
            hint: "Run `adrkeep list` for the IDs in this repository.".to_string(),
        });
    }
    Ok(graph.neighbourhood(&id))
}

pub(crate) fn load_records(
    repo_root: &Path,
    cfg: &ResolvedConfig,
) -> Result<Vec<AdrRecord>, LifecycleError> {
    let records_dir = repo_root.join(&cfg.records_dir);
    if !records_dir.is_dir() {
        return Err(LifecycleError::RecordsDirMissing {
            path: records_dir.display().to_string(),
        });
    }
    let paths = discover_adr_files(&records_dir).map_err(|source| LifecycleError::Io {
        path: records_dir.display().to_string(),
        source,
    })?;
    paths
        .iter()
        .map(|p| parse_adr_file(repo_root, p).map_err(LifecycleError::from))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AdrFrontmatter, FormatVersion};

    pub(crate) fn rec(id: &str, status: AdrStatus) -> AdrRecord {
        AdrRecord {
            adr_uid: format!("docs/adr/{id}-t.md"),
            numeric_id: Some(id.to_string()),
            is_draft_xxxx: false,
            slug: "t".to_string(),
            file_path: format!("docs/adr/{id}-t.md"),
            format_version: FormatVersion::V2Frontmatter,
            title: format!("Title \"{id}\"\nline"),
            frontmatter: AdrFrontmatter {
                status,
                date: "2026-01-01".to_string(),
                archetype: "default".to_string(),
                owners: Vec::new(),
                deciders: Vec::new(),
                tags: Vec::new(),
                affects: Vec::new(),
                review_after: None,
                supersedes: Vec::new(),
                superseded_by: None,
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

    fn sample() -> LineageGraph {
        let mut r1 = rec("0001", AdrStatus::Superseded);
        r1.frontmatter.superseded_by = Some("ADR-0002".to_string());
        let mut r2 = rec("0002", AdrStatus::Superseded);
        r2.frontmatter.supersedes = vec!["0001".to_string()];
        r2.frontmatter.superseded_by = Some("0004".to_string());
        r2.frontmatter.relates_to = vec!["3".to_string(), "0009".to_string()];
        let r3 = rec("0003", AdrStatus::Accepted);
        let mut r4 = rec("0004", AdrStatus::Accepted);
        r4.frontmatter.supersedes = vec!["0002".to_string()];
        let r5 = rec("0005", AdrStatus::Proposed);
        LineageGraph::from_records(&[r4, r2, r1, r3, r5])
    }

    #[test]
    fn merges_both_sides_of_supersession_and_keeps_relates_to() {
        let g = sample();
        let ids: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["0001", "0002", "0003", "0004", "0005"]);
        let edges: Vec<(&str, &str, EdgeRelation)> = g
            .edges
            .iter()
            .map(|e| (e.from.as_str(), e.to.as_str(), e.relation))
            .collect();
        assert_eq!(
            edges,
            [
                ("0002", "0001", EdgeRelation::Supersedes),
                ("0002", "0003", EdgeRelation::RelatesTo),
                ("0002", "0009", EdgeRelation::RelatesTo),
                ("0004", "0002", EdgeRelation::Supersedes),
            ]
        );
    }

    #[test]
    fn governing_successor_walks_the_chain_forward() {
        let g = sample();
        assert_eq!(
            g.governing_successor("0001").map(|n| n.id.as_str()),
            Some("0004")
        );
        assert_eq!(
            g.governing_successor("0002").map(|n| n.id.as_str()),
            Some("0004")
        );
        assert!(g.governing_successor("0004").is_none());
        assert!(g.governing_successor("0042").is_none());
    }

    #[test]
    fn governing_successor_stops_on_cycles_and_broken_chains() {
        let mut a = rec("0001", AdrStatus::Superseded);
        a.frontmatter.superseded_by = Some("0002".to_string());
        let mut b = rec("0002", AdrStatus::Superseded);
        b.frontmatter.superseded_by = Some("0001".to_string());
        let g = LineageGraph::from_records(&[a, b]);
        assert!(g.governing_successor("0001").is_none());

        let mut c = rec("0001", AdrStatus::Superseded);
        c.frontmatter.superseded_by = Some("0007".to_string());
        assert!(LineageGraph::from_records(&[c])
            .governing_successor("0001")
            .is_none());
    }

    #[test]
    fn neighbourhood_keeps_chain_and_direct_links_only() {
        let g = sample();
        let n = g.neighbourhood("0001");
        let ids: Vec<&str> = n.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["0001", "0002", "0003", "0004"]);
        assert_eq!(n.edges.len(), 4);
        let lone = g.neighbourhood("0005");
        assert_eq!(lone.nodes.len(), 1);
        assert!(lone.edges.is_empty());
    }

    #[test]
    fn mermaid_styles_status_and_dashes_relations() {
        let md = sample().to_mermaid();
        assert!(md.starts_with("flowchart LR\n"));
        assert!(md.contains("ADR_0004 -->|supersedes| ADR_0002"));
        assert!(md.contains("ADR_0002 -.->|relates to| ADR_0003"));
        assert!(!md.contains("ADR_0009"), "dangling target is not drawn");
        assert!(md.contains("ADR_0003[\"0003: Title '0003' line\"]:::accepted"));
        assert!(md.contains("classDef proposed"));
        assert!(md.contains("classDef superseded"));
        assert!(!md.contains("classDef rejected"));
        assert!(!md.contains("click "));
    }

    #[test]
    fn ids_only_labels_drop_titles_and_restrict_keeps_touched_nodes() {
        let g = sample();
        let md = g.to_mermaid_ids_only();
        assert!(md.contains("ADR_0003[\"0003\"]:::accepted"));
        assert!(!md.contains("Title"));
        let linked = g.restrict(|e| e.relation == EdgeRelation::RelatesTo);
        let ids: Vec<&str> = linked.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["0002", "0003"], "dangling 0009 edge dropped");
        assert_eq!(linked.edges.len(), 1);
    }

    #[test]
    fn normalizes_ids_and_mermaid_names() {
        assert_eq!(normalize_id(" ADR-12 "), "0012");
        assert_eq!(normalize_id("7"), "0007");
        assert_eq!(normalize_id("draft-slug"), "draft-slug");
        assert_eq!(normalize_id("12345"), "12345");
        assert_eq!(normalize_id("adr-records-in-git"), "adr-records-in-git");
        assert_eq!(normalize_id("XXXX-new-idea"), "XXXX-new-idea");
        assert_eq!(mermaid_node("0002"), "ADR_0002");
        assert_eq!(mermaid_node("new-draft.v2"), "ADR_new_2d_draft_2e_v2");
        assert_ne!(mermaid_node("a-b"), mermaid_node("a_b"));
        assert_ne!(mermaid_node("a_2d_b"), mermaid_node("a-b"));
    }

    #[test]
    fn drafts_use_their_slug_and_style_classes_cover_every_status() {
        let mut d = rec("0000", AdrStatus::Proposed);
        d.numeric_id = None;
        d.slug = "new-idea".to_string();
        let mut n = rec("1234", AdrStatus::Accepted);
        n.slug = "x".to_string();
        let mut numeric_slug = rec("0000", AdrStatus::Proposed);
        numeric_slug.numeric_id = None;
        numeric_slug.slug = "1234".to_string();
        let g = LineageGraph::from_records(&[d, n, numeric_slug]);
        let ids: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(
            ids,
            ["1234", "XXXX-1234", "XXXX-new-idea"],
            "drafts never collide with numbers"
        );
        for s in [
            "accepted",
            "proposed",
            "rejected",
            "superseded",
            "deprecated",
        ] {
            assert!(class_style(s).starts_with("fill:"));
        }
    }
}
