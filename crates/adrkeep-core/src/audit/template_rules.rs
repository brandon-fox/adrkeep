//! Template-decision rules: `ADR014` (template drift) and `ADR015` (empty required section),
//! plus the "template in force" lookup that `ADR004` uses for records written after a switch.

use std::path::Path;

use crate::config::ResolvedConfig;
use crate::models::{AdrStatus, AuditFinding, AuditSeverity, FormatVersion};
use crate::templates::resolve_archetype;

use super::rules::{finding, is_record_grandfathered, ParsedAuditDoc};

/// One template decision: its numeric ID and the archetype it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TemplateEntry {
    pub(crate) id: u32,
    pub(crate) template: String,
}

fn is_template_doc(doc: &ParsedAuditDoc) -> bool {
    doc.record.frontmatter.decides.as_deref() == Some("template")
}

fn numeric(doc: &ParsedAuditDoc) -> Option<u32> {
    doc.record.numeric_id.as_deref()?.parse().ok()
}

/// Every accepted or superseded template decision, oldest first (history included).
pub(crate) fn template_history(docs: &[ParsedAuditDoc]) -> Vec<TemplateEntry> {
    let mut out: Vec<TemplateEntry> = docs
        .iter()
        .filter(|d| is_template_doc(d))
        .filter(|d| {
            matches!(
                d.record.frontmatter.status,
                AdrStatus::Accepted | AdrStatus::Superseded
            )
        })
        .filter_map(|d| {
            Some(TemplateEntry {
                id: numeric(d)?,
                template: d.record.frontmatter.template.clone()?,
            })
        })
        .collect();
    out.sort_by_key(|e| e.id);
    out
}

/// The template named by the template decision with the highest ID below `id`.
pub(crate) fn template_in_force(history: &[TemplateEntry], id: u32) -> Option<&TemplateEntry> {
    history.iter().rev().find(|e| e.id < id)
}

fn live_template_docs(docs: &[ParsedAuditDoc]) -> Vec<&ParsedAuditDoc> {
    let mut live: Vec<&ParsedAuditDoc> = docs
        .iter()
        .filter(|d| is_template_doc(d))
        .filter(|d| d.record.frontmatter.status == AdrStatus::Accepted)
        .filter(|d| d.record.frontmatter.superseded_by.is_none())
        .collect();
    live.sort_by_key(|d| numeric(d));
    live
}

/// Name of the live template decision, or `None` when the repository has no template ADR.
pub(crate) fn live_template(docs: &[ParsedAuditDoc]) -> Option<String> {
    live_template_docs(docs)
        .last()
        .and_then(|d| d.record.frontmatter.template.clone())
}

/// `ADR014`: `default_archetype` must equal the single live template decision.
/// A repository with no template decision at all produces no finding (opt-in).
pub(crate) fn check_adr014(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    docs: &[ParsedAuditDoc],
    out: &mut Vec<AuditFinding>,
) {
    // Enforcement starts once a template decision has been accepted; a proposal or a
    // rejection alone leaves the repository untouched.
    let activated = docs.iter().filter(|d| is_template_doc(d)).any(|d| {
        matches!(
            d.record.frontmatter.status,
            AdrStatus::Accepted | AdrStatus::Superseded | AdrStatus::Deprecated
        )
    });
    if !activated {
        return;
    }
    let live = live_template_docs(docs);
    let Some(newest) = live.last() else {
        if let Some(any) = docs
            .iter()
            .find(|d| is_template_doc(d) && d.record.frontmatter.status != AdrStatus::Proposed)
        {
            out.push(finding(
                "ADR014",
                AuditSeverity::Error,
                &any.record,
                any.yaml_key_line("decides", any.yaml_start_line),
                false,
                "Template decisions exist but none is accepted and live.",
                "Run `adrkeep propose --type template-decision --template <name>` and accept it.",
            ));
        }
        return;
    };
    let line = newest.yaml_key_line("template", newest.yaml_start_line);
    if live.len() > 1 {
        let ids: Vec<&str> = live
            .iter()
            .filter_map(|d| d.record.numeric_id.as_deref())
            .collect();
        out.push(finding(
            "ADR014",
            AuditSeverity::Error,
            &newest.record,
            line,
            false,
            format!(
                "More than one template decision is live: {}.",
                ids.join(", ")
            ),
            "Supersede the older one, or re-run `adrkeep accept` to finish an interrupted switch.",
        ));
        return;
    }
    let Some(template) = newest.record.frontmatter.template.as_deref() else {
        out.push(finding(
            "ADR014",
            AuditSeverity::Error,
            &newest.record,
            line,
            false,
            "Template decision has no `template` value.",
            "Add `template: <archetype>` to its frontmatter.",
        ));
        return;
    };
    if resolve_archetype(repo_root, cfg, template).is_err() {
        out.push(finding(
            "ADR014",
            AuditSeverity::Error,
            &newest.record,
            line,
            false,
            format!("Template decision names unknown archetype '{template}'."),
            "Use an archetype listed by `adrkeep templates list`.",
        ));
    } else if cfg.default_archetype != template {
        out.push(finding(
            "ADR014",
            AuditSeverity::Error,
            &newest.record,
            line,
            false,
            format!(
                "default_archetype is '{}' but the live template decision names '{template}'.",
                cfg.default_archetype
            ),
            "Change `.adr.toml` back, or record the change with `adrkeep propose --type template-decision --template <name>`.",
        ));
    }
}

/// `ADR004` extension: a general-purpose record must use the template in force at its ID.
pub(crate) fn check_template_in_force(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    doc: &ParsedAuditDoc,
    history: &[TemplateEntry],
    grandfathered: bool,
    out: &mut Vec<AuditFinding>,
) {
    let rec = &doc.record;
    if rec.format_version != FormatVersion::V2Frontmatter || is_template_doc(doc) {
        return;
    }
    let Some(id) = numeric(doc) else { return };
    let Some(entry) = template_in_force(history, id) else {
        return;
    };
    let own = rec.frontmatter.archetype.as_str();
    if own == entry.template {
        return;
    }
    // Special-purpose archetypes demand extra frontmatter or a TTL (waivers, contracts), or
    // are the template-decision record itself. Every other archetype is general purpose.
    let Ok(arch) = resolve_archetype(repo_root, cfg, own) else {
        return;
    };
    let special = arch.schema.max_ttl_days.is_some()
        || arch.schema.required_frontmatter.iter().any(|c| c.required);
    if !special {
        out.push(finding(
            "ADR004",
            AuditSeverity::Error,
            rec,
            doc.yaml_key_line("archetype", doc.yaml_start_line),
            grandfathered,
            format!(
                "Record uses archetype '{own}' but template decision {:04} names '{}'.",
                entry.id, entry.template
            ),
            format!(
                "Redraft the record under the '{}' template.",
                entry.template
            ),
        ));
    }
}

/// True when `markdown` holds rendered text: something alphanumeric outside HTML comments and
/// fenced code. A closing fence must repeat the opening character, and fence markers inside a
/// comment do not count.
fn has_text(markdown: &str) -> bool {
    let mut fence: Option<char> = None;
    let mut in_comment = false;
    for line in markdown.lines() {
        let trimmed = line.trim();
        if !in_comment {
            let marker = [('`', "```"), ('~', "~~~")]
                .into_iter()
                .find(|(_, m)| trimmed.starts_with(m))
                .map(|(c, _)| c);
            match (fence, marker) {
                (Some(open), Some(c)) if open == c => {
                    fence = None;
                    continue;
                }
                (None, Some(c)) => {
                    fence = Some(c);
                    continue;
                }
                _ => {}
            }
        }
        if fence.is_some() {
            continue;
        }
        let mut rest = trimmed;
        let mut text = String::new();
        while !rest.is_empty() {
            if in_comment {
                match rest.find("-->") {
                    Some(end) => {
                        in_comment = false;
                        rest = &rest[end + 3..];
                    }
                    None => rest = "",
                }
            } else {
                match rest.find("<!--") {
                    Some(start) => {
                        text.push_str(&rest[..start]);
                        in_comment = true;
                        rest = &rest[start + 4..];
                    }
                    None => {
                        text.push_str(rest);
                        rest = "";
                    }
                }
            }
        }
        if text.chars().any(char::is_alphanumeric) {
            return true;
        }
    }
    false
}

/// `ADR015`: an accepted Format v2 record must have text in every required section.
pub(crate) fn check_adr015(
    repo_root: &Path,
    cfg: &ResolvedConfig,
    doc: &ParsedAuditDoc,
    out: &mut Vec<AuditFinding>,
) {
    let rec = &doc.record;
    if rec.frontmatter.status != AdrStatus::Accepted
        || rec.format_version != FormatVersion::V2Frontmatter
    {
        return;
    }
    let Ok(arch) = resolve_archetype(repo_root, cfg, &rec.frontmatter.archetype) else {
        return;
    };
    let grandfathered = is_record_grandfathered(rec, cfg);
    for req in arch.schema.required_sections.iter().filter(|r| r.required) {
        let Some(idx) = rec.sections.iter().position(|sec| {
            let actual = sec.heading_text.trim();
            actual.eq_ignore_ascii_case(req.heading.trim())
                || req
                    .aliases
                    .iter()
                    .any(|a| actual.eq_ignore_ascii_case(a.trim()))
        }) else {
            continue; // a missing section is ADR004's finding
        };
        let sec = &rec.sections[idx];
        let child_has_text = rec.sections[idx + 1..]
            .iter()
            .take_while(|s| s.heading_level > sec.heading_level)
            .any(|s| has_text(&s.body_markdown));
        if !has_text(&sec.body_markdown) && !child_has_text {
            out.push(finding(
                "ADR015",
                AuditSeverity::Error,
                rec,
                sec.line_start,
                grandfathered,
                format!("Required section '## {}' is empty.", sec.heading_text.trim()),
                "Write the section, or remove the record from the log if the decision was never made.",
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_text_ignores_comments_fences_and_blank_lines() {
        assert!(!has_text("\n  \n"));
        assert!(!has_text("<!-- note -->\n"));
        assert!(!has_text("<!--\nmulti\nline\n-->\n"));
        assert!(!has_text("```\ncode\n```\n"));
        assert!(has_text("<!-- c --> real\n"));
        assert!(has_text("<!-- c -->\nreal\n"));
        // Markdown-only constructs and mismatched fences.
        assert!(!has_text("- \n---\n* \n"));
        assert!(!has_text("```\ntext\n~~~\nmore\n```\n"));
        assert!(has_text("```\ncode\n```\nafter\n"));
        assert!(!has_text("<!--\n```\n-->\n"));
    }

    #[test]
    fn template_in_force_picks_the_highest_id_below() {
        let history = vec![
            TemplateEntry {
                id: 1,
                template: "default".into(),
            },
            TemplateEntry {
                id: 5,
                template: "madr-4".into(),
            },
        ];
        assert!(template_in_force(&history, 1).is_none());
        assert_eq!(template_in_force(&history, 3).unwrap().template, "default");
        assert_eq!(template_in_force(&history, 6).unwrap().template, "madr-4");
        assert_eq!(template_in_force(&history, 5).unwrap().template, "default");
    }

    mod chains {
        use super::super::super::{run_audit, AuditOptions};
        use crate::config::ResolvedConfig;
        use crate::lifecycle::{init_repo, propose_adr, transition_proposed, DraftInput};
        use crate::models::{AdrStatus, FormatVersion};
        use proptest::prelude::*;
        use std::collections::BTreeMap;
        use tempfile::TempDir;

        const NAMES: [&str; 4] = ["default", "madr-2", "madr-3", "madr-4"];

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(12))]

            // Any chain of template switches leaves exactly one live template decision,
            // the config follows it, and the audit stays clean.
            #[test]
            fn any_switch_chain_ends_with_one_live_template(picks in proptest::collection::vec(0usize..4, 1..5)) {
                let dir = TempDir::new().unwrap();
                let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).unwrap();
                init_repo(dir.path(), &cfg, FormatVersion::V2Frontmatter, true).unwrap();
                let mut last = "default";
                for pick in picks {
                    let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).unwrap();
                    let name = NAMES[pick];
                    if name == last {
                        continue;
                    }
                    propose_adr(
                        dir.path(),
                        &cfg,
                        &format!("Use {name} as the ADR template"),
                        &DraftInput {
                            archetype: Some("template-decision".to_string()),
                            template: Some(name.to_string()),
                            ..DraftInput::default()
                        },
                        None,
                    )
                    .unwrap();
                    transition_proposed(dir.path(), &cfg, None, AdrStatus::Accepted).unwrap();
                    last = name;
                }
                let cfg = ResolvedConfig::load(dir.path(), &BTreeMap::new()).unwrap();
                let report = run_audit(dir.path(), &cfg, &AuditOptions::default()).unwrap();
                prop_assert_eq!(report.error_count, 0, "{:?}", report.findings);
                prop_assert_eq!(report.template_decision.as_deref(), Some(last));
            }
        }
    }
}
