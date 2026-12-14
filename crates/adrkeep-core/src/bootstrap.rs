//! Agent and MCP workspace bootstrapper (`adr init --agents`, `adr init --mcp`).
//!
//! Creates and updates the ADR skill pack under `.agents/skills/adr-*/SKILL.md`,
//! a bounded `AGENTS.md` governance block, and `.mcp.json` safely and
//! idempotently without clobbering user-authored instructions or unrelated MCP
//! server entries.
//!
//! The skill texts live once, in `crates/adrkeep-core/skills/`, and are embedded
//! here; [`AGENT_SKILLS`](crate::bootstrap::AGENT_SKILLS) is the single source every emitter (this bootstrapper,
//! the Claude Code plugin, the Gemini CLI extension) copies from.

use crate::lifecycle::LifecycleError;
use crate::parser::writer::atomic_write_str;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

/// One task-shaped agent skill: its directory name and full `SKILL.md` text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentSkill {
    /// Skill name, used as the directory under `skills/` and in the frontmatter.
    pub name: &'static str,
    /// Complete `SKILL.md` contents, frontmatter included.
    pub content: &'static str,
}

/// The ADR skill pack, in the order agents should meet it.
pub const AGENT_SKILLS: &[AgentSkill] = &[
    AgentSkill {
        name: "adr-guardrails",
        content: include_str!("../skills/adr-guardrails/SKILL.md"),
    },
    AgentSkill {
        name: "adr-propose",
        content: include_str!("../skills/adr-propose/SKILL.md"),
    },
    AgentSkill {
        name: "adr-lifecycle",
        content: include_str!("../skills/adr-lifecycle/SKILL.md"),
    },
    AgentSkill {
        name: "adr-review",
        content: include_str!("../skills/adr-review/SKILL.md"),
    },
];

const SKILLS_DIR: &str = ".agents/skills";
const AGENTS_START_MARKER: &str = "<!-- adrkeep:agents:start -->";
const AGENTS_END_MARKER: &str = "<!-- adrkeep:agents:end -->";

/// Path of the single `adr` skill that `init --agents` wrote before the skill pack.
const LEGACY_SKILL_REL_PATH: &str = ".agents/skills/adr/SKILL.md";

/// Exact text of that legacy skill. It is removed only when unedited, so a
/// team's own changes to it are never deleted.
const LEGACY_SKILL_CONTENT: &str = r#"---
name: adr
description: Architecture Decision Record workflow using `adrkeep` offline CLI and stdio MCP.
---

# ADR Workflow (`adrkeep`)

1. Run `adrkeep capabilities --json` before changing architecture so commands, audit rules, and JSON contracts are known.
2. Inspect scoped architectural constraints via `adrkeep context <paths...> --json` or `adrkeep context --diff <base> --json` (or MCP tool `adr_context_for_paths`).
3. **Never** apply decisions listed under `do_not_follow` (`rejected`, `deprecated`, or `superseded`).
4. Never invoke interactive commands without `--non-interactive` or `--json` when running headlessly.
5. Before finishing architectural changes, run `adrkeep audit --pre-merge --format json`.
"#;

/// Repository-relative path of a skill's `SKILL.md`.
fn skill_rel_path(skill: &AgentSkill) -> String {
    format!("{SKILLS_DIR}/{}/SKILL.md", skill.name)
}

const MANAGED_AGENTS_BLOCK: &str = r#"<!-- adrkeep:agents:start -->
## Architecture Decision Records (`adrkeep`)

- Query scoped decisions before editing code: `adrkeep context <paths...> --json` with the files you will change (add `--diff <base>` on a branch).
- Enforce **Invariant I6**: treat `do_not_follow` records (`superseded`, `rejected`, `deprecated`) as hard negative guardrails.
- Before opening or updating a pull request, validate governance with `adrkeep audit --pre-merge --format json`.
- Headless MCP integration is available offline over stdio via `adrkeep mcp` (configured in `.mcp.json`).
<!-- adrkeep:agents:end -->"#;

/// Summary of repository-relative files created or updated by [`bootstrap_agent_files`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapReport {
    /// Repository-relative paths written during bootstrapping (omits unchanged files).
    pub affected_files: Vec<String>,
    /// Repository-relative paths deleted during bootstrapping (an unedited legacy skill).
    pub removed_files: Vec<String>,
}

/// Idempotently creates or updates AI agent skill instructions, `AGENTS.md`, and `.mcp.json`.
///
/// Passing `agents = true` implies `mcp = true`. Unchanged files are skipped so
/// repeated runs report empty `affected_files`. The skill files are owned by
/// adrkeep: each run rewrites them to the embedded text, so team guidance
/// belongs in a skill of its own name.
pub fn bootstrap_agent_files(
    repo_root: &Path,
    agents: bool,
    mcp: bool,
) -> Result<BootstrapReport, LifecycleError> {
    let mut affected = Vec::new();
    let mut removed = Vec::new();
    if agents {
        for skill in AGENT_SKILLS {
            write_if_changed(
                repo_root,
                &skill_rel_path(skill),
                skill.content,
                &mut affected,
            )?;
        }
        upsert_agents_md(repo_root, &mut affected)?;
    }
    if agents || mcp {
        upsert_mcp_json(repo_root, &mut affected)?;
    }
    // Delete last, so a failure in any write above leaves the legacy skill in place
    // and a retry still reports its removal.
    if agents {
        remove_unedited_legacy_skill(repo_root, &mut removed)?;
    }
    Ok(BootstrapReport {
        affected_files: affected,
        removed_files: removed,
    })
}

fn write_if_changed(
    repo_root: &Path,
    rel: &str,
    desired: &str,
    affected: &mut Vec<String>,
) -> Result<(), LifecycleError> {
    let target = repo_root.join(rel);
    // Avoid rewriting identical content so repeated `adr init --agents` stays a no-op.
    if let Ok(existing) = fs::read_to_string(&target) {
        if existing == desired {
            return Ok(());
        }
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|source| LifecycleError::Io {
            path: rel.to_string(),
            source,
        })?;
    }
    // Persist via atomic same-directory temp rename (temp + persist).
    atomic_write_str(&target, desired).map_err(|source| LifecycleError::Io {
        path: rel.to_string(),
        source,
    })?;
    affected.push(rel.to_string());
    Ok(())
}

fn remove_unedited_legacy_skill(
    repo_root: &Path,
    removed: &mut Vec<String>,
) -> Result<(), LifecycleError> {
    let target = repo_root.join(LEGACY_SKILL_REL_PATH);
    match fs::read_to_string(&target) {
        Ok(existing) if existing == LEGACY_SKILL_CONTENT => {}
        _ => return Ok(()),
    }
    fs::remove_file(&target).map_err(|source| LifecycleError::Io {
        path: LEGACY_SKILL_REL_PATH.to_string(),
        source,
    })?;
    // Drop the directory only when nothing else lives in it.
    if let Some(dir) = target.parent() {
        let _ = fs::remove_dir(dir);
    }
    removed.push(LEGACY_SKILL_REL_PATH.to_string());
    Ok(())
}

fn upsert_agents_md(repo_root: &Path, affected: &mut Vec<String>) -> Result<(), LifecycleError> {
    let rel = "AGENTS.md";
    let path = repo_root.join(rel);
    let desired = if path.exists() {
        let existing = fs::read_to_string(&path).map_err(|source| LifecycleError::Io {
            path: rel.to_string(),
            source,
        })?;
        replace_or_append_agents_block(&existing)
    } else {
        format!("# Repository Agent Instructions\n\n{MANAGED_AGENTS_BLOCK}\n")
    };
    write_if_changed(repo_root, rel, &desired, affected)
}

fn replace_or_append_agents_block(existing: &str) -> String {
    // Replace only the HTML-comment-delimited span so custom team instructions stay intact.
    if let Some(start) = existing.find(AGENTS_START_MARKER) {
        if let Some(rel_end) = existing[start..].find(AGENTS_END_MARKER) {
            let end = start + rel_end + AGENTS_END_MARKER.len();
            let mut out = String::with_capacity(existing.len() + MANAGED_AGENTS_BLOCK.len());
            out.push_str(&existing[..start]);
            out.push_str(MANAGED_AGENTS_BLOCK);
            out.push_str(&existing[end..]);
            return out;
        }
    }
    let trimmed = existing.trim_end_matches(['\r', '\n']);
    if trimmed.is_empty() {
        format!("{MANAGED_AGENTS_BLOCK}\n")
    } else {
        format!("{trimmed}\n\n{MANAGED_AGENTS_BLOCK}\n")
    }
}

fn upsert_mcp_json(repo_root: &Path, affected: &mut Vec<String>) -> Result<(), LifecycleError> {
    let rel = ".mcp.json";
    let path = repo_root.join(rel);
    let existing_raw = if path.exists() {
        Some(
            fs::read_to_string(&path).map_err(|source| LifecycleError::Io {
                path: rel.to_string(),
                source,
            })?,
        )
    } else {
        None
    };

    let mut root: Value = match existing_raw.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            serde_json::from_str(raw).map_err(|err| LifecycleError::InvalidInput {
                message: format!("Existing .mcp.json is not valid JSON: {err}"),
                hint:
                    "Fix .mcp.json syntax before running `adrkeep init --mcp` or `adrkeep init --agents`."
                        .to_string(),
            })?
        }
        _ => Value::Object(Map::new()),
    };

    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| LifecycleError::InvalidInput {
            message: "Existing .mcp.json root must be a JSON object.".to_string(),
            hint: "Replace .mcp.json root with `{}` or `{\"mcpServers\": {}}`.".to_string(),
        })?;

    // Merge under `mcpServers.adrkeep` while preserving unrelated top-level keys and servers.
    if !root_obj.contains_key("mcpServers") {
        root_obj.insert("mcpServers".to_string(), Value::Object(Map::new()));
    }
    let servers_obj = root_obj
        .get_mut("mcpServers")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| LifecycleError::InvalidInput {
            message: "Existing .mcp.json field `mcpServers` must be a JSON object.".to_string(),
            hint: "Update `mcpServers` in .mcp.json to an object before merging `adrkeep`."
                .to_string(),
        })?;

    let desired_entry = json!({
        "command": "adrkeep",
        "args": ["mcp"]
    });
    if servers_obj.get("adrkeep") == Some(&desired_entry) && existing_raw.is_some() {
        return Ok(());
    }
    servers_obj.insert("adrkeep".to_string(), desired_entry);

    let mut serialized =
        serde_json::to_string_pretty(&root).map_err(|err| LifecycleError::InvalidInput {
            message: format!("Failed to serialize .mcp.json: {err}"),
            hint: "Verify JSON fields in .mcp.json.".to_string(),
        })?;
    serialized.push('\n');
    write_if_changed(repo_root, rel, &serialized, affected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn bootstrap_creates_and_updates_idempotently_preserving_existing_entries() {
        let dir = TempDir::new().expect("tempdir");
        fs::write(
            dir.path().join("AGENTS.md"),
            "# Team Rules\n\nFollow Rust style.\n",
        )
        .expect("write AGENTS");
        fs::write(
            dir.path().join(".mcp.json"),
            r#"{"mcpServers":{"other-server":{"command":"other","args":[]}},"custom":true}"#,
        )
        .expect("write mcp");

        let first = bootstrap_agent_files(dir.path(), true, false).expect("first bootstrap");
        assert_eq!(
            first.affected_files,
            vec![
                ".agents/skills/adr-guardrails/SKILL.md",
                ".agents/skills/adr-propose/SKILL.md",
                ".agents/skills/adr-lifecycle/SKILL.md",
                ".agents/skills/adr-review/SKILL.md",
                "AGENTS.md",
                ".mcp.json"
            ]
        );

        let agents_md = fs::read_to_string(dir.path().join("AGENTS.md")).expect("read AGENTS");
        assert!(agents_md.contains("# Team Rules"));
        assert_eq!(agents_md.matches(AGENTS_START_MARKER).count(), 1);

        let mcp_val: Value =
            serde_json::from_str(&fs::read_to_string(dir.path().join(".mcp.json")).unwrap())
                .expect("parse mcp");
        assert_eq!(mcp_val["custom"], json!(true));
        assert_eq!(
            mcp_val["mcpServers"]["other-server"]["command"],
            json!("other")
        );
        assert_eq!(
            mcp_val["mcpServers"]["adrkeep"]["command"],
            json!("adrkeep")
        );
        assert_eq!(mcp_val["mcpServers"]["adrkeep"]["args"], json!(["mcp"]));

        // Second run is a clean no-op
        let second = bootstrap_agent_files(dir.path(), true, false).expect("second bootstrap");
        assert!(second.affected_files.is_empty());
    }

    #[test]
    fn bootstrap_mcp_only_does_not_create_agents_files() {
        let dir = TempDir::new().expect("tempdir");
        let report = bootstrap_agent_files(dir.path(), false, true).expect("mcp only");
        assert_eq!(report.affected_files, vec![".mcp.json"]);
        assert!(!dir.path().join("AGENTS.md").exists());
        assert!(!dir.path().join(SKILLS_DIR).exists());
    }

    #[test]
    fn skill_frontmatter_names_match_their_directories() {
        for skill in AGENT_SKILLS {
            let expected = format!("---\nname: {}\ndescription: ", skill.name);
            assert!(
                skill.content.starts_with(&expected),
                "{} must open with name and description frontmatter",
                skill.name
            );
        }
    }

    #[test]
    fn failed_bootstrap_keeps_legacy_skill_for_the_retry() {
        let dir = TempDir::new().expect("tempdir");
        let legacy = dir.path().join(LEGACY_SKILL_REL_PATH);
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        fs::write(&legacy, LEGACY_SKILL_CONTENT).unwrap();
        fs::write(dir.path().join(".mcp.json"), "{ invalid json").unwrap();

        assert!(bootstrap_agent_files(dir.path(), true, false).is_err());
        assert!(legacy.exists());

        fs::write(dir.path().join(".mcp.json"), "{}").unwrap();
        let retry = bootstrap_agent_files(dir.path(), true, false).expect("retry");
        assert_eq!(retry.removed_files, vec![LEGACY_SKILL_REL_PATH]);
    }

    #[test]
    fn bootstrap_removes_unedited_legacy_skill_and_keeps_edited_one() {
        let dir = TempDir::new().expect("tempdir");
        let legacy = dir.path().join(LEGACY_SKILL_REL_PATH);
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        fs::write(&legacy, LEGACY_SKILL_CONTENT).unwrap();
        let report = bootstrap_agent_files(dir.path(), true, false).expect("bootstrap");
        assert_eq!(report.removed_files, vec![LEGACY_SKILL_REL_PATH]);
        assert!(!legacy.parent().unwrap().exists());

        let edited = format!("{LEGACY_SKILL_CONTENT}\n6. Team rule.\n");
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        fs::write(&legacy, &edited).unwrap();
        let report = bootstrap_agent_files(dir.path(), true, false).expect("bootstrap");
        assert!(report.affected_files.is_empty());
        assert!(report.removed_files.is_empty());
        assert_eq!(fs::read_to_string(&legacy).unwrap(), edited);
    }

    #[test]
    fn bootstrap_rejects_malformed_mcp_json() {
        let dir = TempDir::new().expect("tempdir");
        fs::write(dir.path().join(".mcp.json"), "{ invalid json").expect("write bad json");
        let err = bootstrap_agent_files(dir.path(), false, true).unwrap_err();
        assert!(err.to_string().contains("not valid JSON"));
    }
}
