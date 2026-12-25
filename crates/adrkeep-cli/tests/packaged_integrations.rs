//! Keeps the Claude Code plugin and Gemini CLI extension under `integrations/`
//! generated from the one owner of each fact.
//!
//! Skill texts are owned by `adrkeep_core::bootstrap::AGENT_SKILLS` (embedded
//! from `crates/adrkeep-core/skills/`); the packaged `skills/*/SKILL.md` copies
//! must match byte for byte. The MCP entry must match what `init --mcp` writes,
//! and the Gemini manifest version must match the workspace version
//! (release-please bumps both). Regenerate the skill copies with:
//!
//! ```text
//! UPDATE_PACKAGES=1 cargo test -p adrkeep-cli --test packaged_integrations
//! ```

use adrkeep_core::bootstrap::AGENT_SKILLS;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const PACKAGES: &[&str] = &[
    "integrations/claude-plugin",
    "integrations/gemini-extension",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(rel: &str) -> Value {
    let raw = fs::read_to_string(repo_root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

// @req:agent-context-mcp/packaged-agent-integrations
#[test]
fn packaged_skills_match_agent_skills() {
    let update = std::env::var_os("UPDATE_PACKAGES").is_some();
    let mut stale = Vec::new();
    for package in PACKAGES {
        let skills_dir = repo_root().join(package).join("skills");
        for skill in AGENT_SKILLS {
            let path = skills_dir.join(skill.name).join("SKILL.md");
            let current = fs::read_to_string(&path).ok();
            if current.as_deref() == Some(skill.content) {
                continue;
            }
            if update {
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(&path, skill.content).unwrap();
            } else {
                stale.push(format!("{package}/skills/{}/SKILL.md", skill.name));
            }
        }
        // A packaged skill that no longer exists in AGENT_SKILLS is drift too.
        if let Ok(entries) = fs::read_dir(&skills_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if AGENT_SKILLS.iter().any(|s| s.name == name) {
                    continue;
                }
                if update {
                    fs::remove_dir_all(entry.path()).unwrap();
                } else {
                    stale.push(format!("{package}/skills/{name} (not in AGENT_SKILLS)"));
                }
            }
        }
    }
    assert!(
        stale.is_empty(),
        "Packaged skills drifted from crates/adrkeep-core/skills/: {stale:?}. \
         Edit the owner and run `UPDATE_PACKAGES=1 cargo test -p adrkeep-cli --test packaged_integrations`."
    );
}

#[test]
fn packaged_mcp_entries_run_adrkeep_mcp() {
    let expected = json!({ "command": "adrkeep", "args": ["mcp"] });
    for rel in [
        "integrations/claude-plugin/.mcp.json",
        "integrations/gemini-extension/gemini-extension.json",
    ] {
        assert_eq!(read_json(rel)["mcpServers"]["adrkeep"], expected, "{rel}");
    }
}

#[test]
fn manifests_name_the_adrkeep_plugin() {
    let marketplace = read_json(".claude-plugin/marketplace.json");
    assert_eq!(marketplace["plugins"][0]["name"], json!("adrkeep"));
    assert_eq!(
        marketplace["plugins"][0]["source"],
        json!("./integrations/claude-plugin")
    );
    let plugin = read_json("integrations/claude-plugin/.claude-plugin/plugin.json");
    assert_eq!(plugin["name"], json!("adrkeep"));
    // Omitted so Claude Code versions the plugin by commit and picks up every update.
    assert!(plugin.get("version").is_none());

    let gemini = read_json("integrations/gemini-extension/gemini-extension.json");
    assert_eq!(gemini["name"], json!("adrkeep"));
    assert_eq!(gemini["version"], json!(env!("CARGO_PKG_VERSION")));
    // Without contextFileName, Gemini loads a GEMINI.md from the extension root; keep none there.
    assert!(gemini.get("contextFileName").is_none());
    assert!(!repo_root()
        .join("integrations/gemini-extension/GEMINI.md")
        .exists());
}

/// Exit code 2 from a `PreToolUse` hook blocks the edit, and clap exits 2 for a flag that an
/// older adrkeep does not know.
#[test]
fn plugin_hook_cannot_block_an_edit() {
    let hooks = read_json("integrations/claude-plugin/hooks/hooks.json");
    let command = hooks["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(command.starts_with("adrkeep context --hook"), "{command}");
    assert!(command.ends_with("|| exit 0"), "{command}");
}
