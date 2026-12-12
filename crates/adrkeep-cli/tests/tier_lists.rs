//! Keeps the ADR-0008 tier lists in `README.md` and `docs/index.md` generated from code.
//!
//! `adrkeep_core::models` owns each command's tier (`builtin_command_catalog`) and the
//! tier of non-command surfaces (`builtin_surface_tiers`). Command order and aliases come
//! from the binary's own `--help`. This test rewrites the block between the
//! `BEGIN GENERATED: tiers` and `END GENERATED: tiers` markers and fails when a committed
//! file differs. Regenerate with:
//!
//! ```text
//! UPDATE_DOCS=1 cargo test -p adrkeep-cli --test tier_lists
//! ```

use std::path::{Path, PathBuf};
use std::process::Command;

use adrkeep_core::models::{builtin_command_catalog, builtin_surface_tiers, SupportTier};

const BIN: &str = env!("CARGO_BIN_EXE_adrkeep");
const BEGIN: &str = "<!-- BEGIN GENERATED: tiers";
const END: &str = "<!-- END GENERATED: tiers -->";
const FILES: [&str; 2] = ["README.md", "docs/index.md"];

/// `(name, alias)` for each subcommand, in `adrkeep --help` order.
fn help_commands() -> Vec<(String, Option<String>)> {
    let out = Command::new(BIN)
        .arg("--help")
        .env_remove("ADRKEEP_INVOKED_AS")
        .output()
        .expect("run adrkeep --help");
    let text = String::from_utf8(out.stdout).expect("utf-8 help");
    text.lines()
        .skip_while(|l| l.trim_end() != "Commands:")
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .filter(|l| !l[2..].starts_with(' '))
        .filter_map(|l| {
            let name = l.split_whitespace().next()?.to_owned();
            let alias = l
                .split("[alias: ")
                .nth(1)
                .and_then(|rest| rest.split(']').next())
                .map(str::to_owned);
            (name != "help").then_some((name, alias))
        })
        .collect()
}

fn label(tier: SupportTier) -> &'static str {
    match tier {
        SupportTier::Supported => "Supported (v0.1 contract)",
        SupportTier::Experimental => "Experimental (outside semver)",
        SupportTier::Deferred => "Deferred (present in the code, not supported)",
    }
}

fn join(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// The generated bullet list, one line per tier, without indentation.
fn tier_lines() -> Vec<String> {
    let catalog = builtin_command_catalog();
    let help = help_commands();
    for cmd in &catalog {
        assert!(
            help.iter().any(|(name, _)| *name == cmd.name),
            "catalog command `{}` is missing from `adrkeep --help`",
            cmd.name
        );
    }
    let surfaces = builtin_surface_tiers();
    SupportTier::ALL
        .into_iter()
        .map(|tier| {
            let mut items: Vec<String> = help
                .iter()
                .filter_map(|(name, alias)| {
                    let cmd = catalog.iter().find(|c| c.name == *name);
                    let cmd = cmd.unwrap_or_else(|| {
                        panic!("`adrkeep {name}` has no entry in builtin_command_catalog")
                    });
                    (cmd.tier == tier).then(|| match alias {
                        Some(alias) => format!("`{name}`/`{alias}`"),
                        None => format!("`{name}`"),
                    })
                })
                .collect();
            items.extend(
                surfaces
                    .iter()
                    .filter(|(_, t)| *t == tier)
                    .map(|(text, _)| (*text).to_owned()),
            );
            format!("* **{}:** {}.", label(tier), join(&items))
        })
        .collect()
}

/// Replaces the marked block in `doc`, keeping the indentation of the BEGIN marker.
fn rewrite(doc: &str, lines: &[String]) -> Option<String> {
    let start = doc.find(BEGIN)?;
    let line_start = doc[..start].rfind('\n').map_or(0, |i| i + 1);
    let indent = &doc[line_start..start];
    let marker_end = start + doc[start..].find('\n')? + 1;
    let end = marker_end + doc[marker_end..].find(END)?;
    let end_line_start = doc[..end].rfind('\n').map_or(0, |i| i + 1);
    let body: String = lines.iter().map(|l| format!("{indent}{l}\n")).collect();
    Some(format!(
        "{}{}{}",
        &doc[..marker_end],
        body,
        &doc[end_line_start..]
    ))
}

fn repo_path(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn tier_lists_match_code() {
    let lines = tier_lines();
    let update = std::env::var_os("UPDATE_DOCS").is_some();
    let mut stale = Vec::new();
    for rel in FILES {
        let path = repo_path(rel);
        let actual = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {rel}: {e}"))
            .replace("\r\n", "\n");
        let expected = rewrite(&actual, &lines)
            .unwrap_or_else(|| panic!("{rel} lacks the `{BEGIN}` / `{END}` markers"));
        if actual == expected {
            continue;
        }
        if update {
            std::fs::write(&path, expected).unwrap_or_else(|e| panic!("write {rel}: {e}"));
        } else {
            stale.push(rel);
        }
    }
    assert!(
        stale.is_empty(),
        "tier lists in {stale:?} are out of date with adrkeep_core::models.\n\
         Regenerate them: UPDATE_DOCS=1 cargo test -p adrkeep-cli --test tier_lists"
    );
}

#[test]
fn rewrite_keeps_indentation_and_surrounding_text() {
    let doc = "a\n    <!-- BEGIN GENERATED: tiers (x) -->\n    old\n    <!-- END GENERATED: tiers -->\nb\n";
    let got = rewrite(doc, &["* new".to_owned()]).unwrap();
    assert_eq!(
        got,
        "a\n    <!-- BEGIN GENERATED: tiers (x) -->\n    * new\n    <!-- END GENERATED: tiers -->\nb\n"
    );
}

#[test]
fn join_uses_serial_comma() {
    let v = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    assert_eq!(join(&v(&["a"])), "a");
    assert_eq!(join(&v(&["a", "b"])), "a and b");
    assert_eq!(join(&v(&["a", "b", "c"])), "a, b, and c");
}
