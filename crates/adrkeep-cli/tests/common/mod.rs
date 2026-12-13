//! Helpers shared by the docs generators (`cli_reference.rs`, `tier_lists.rs`).

use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_adrkeep");

/// `adrkeep <path> --help`, normalised for committing to Markdown.
pub fn help(path: &[&str]) -> String {
    let out = Command::new(BIN)
        .args(path)
        .arg("--help")
        .env_remove("ADRKEEP_INVOKED_AS")
        .output()
        .expect("run adrkeep --help");
    assert!(
        out.status.success(),
        "`adrkeep {} --help` failed",
        path.join(" ")
    );
    String::from_utf8(out.stdout)
        .expect("utf-8 help")
        .replace("\r\n", "\n")
        // Windows argv[0] carries the extension; the page documents the command name.
        .replace("adrkeep.exe", "adrkeep")
        // Clap pads blank lines inside option blocks; strip so whitespace hooks leave the page alone.
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim_end()
        .to_owned()
}

/// The lines under clap's `Commands:` heading that start a subcommand, minus `help`.
pub fn command_lines(help_text: &str) -> Vec<&str> {
    help_text
        .lines()
        .skip_while(|l| l.trim_end() != "Commands:")
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        // Wrapped description lines are indented further than the two-space name column.
        .filter(|l| !l[2..].starts_with(' '))
        .filter(|l| l.split_whitespace().next() != Some("help"))
        .collect()
}
