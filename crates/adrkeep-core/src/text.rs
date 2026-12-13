//! Making ADR-derived text safe to print to a terminal or CI log.

use std::borrow::Cow;

/// Escapes control characters other than `\n` and `\t` as `\u{XX}`, so titles, messages and
/// paths read from ADR files cannot carry terminal escape sequences (ANSI colors, OSC 8
/// hyperlinks, OSC 52 clipboard writes) or rewrite the current line with `\r`.
pub fn terminal_safe(text: &str) -> Cow<'_, str> {
    if !text.chars().any(needs_escape) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        if needs_escape(c) {
            out.push_str(&format!("\\u{{{:x}}}", u32::from(c)));
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

/// Like [`terminal_safe`] but also escapes `\n` and `\t`, for a field (a file name, a title)
/// that is printed inside one line of output and must not start a forged line of its own.
pub fn single_line(text: &str) -> Cow<'_, str> {
    if !text.chars().any(char::is_control) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.chars()
            .map(|c| {
                if c.is_control() {
                    format!("\\u{{{:x}}}", u32::from(c))
                } else {
                    c.to_string()
                }
            })
            .collect(),
    )
}

fn needs_escape(c: char) -> bool {
    c.is_control() && c != '\n' && c != '\t'
}

#[cfg(test)]
mod tests {
    use super::{single_line, terminal_safe};

    #[test]
    fn single_line_escapes_newlines_too() {
        assert_eq!(single_line("ok.md"), "ok.md");
        assert_eq!(
            single_line("a.md\nerror [ADR001] x"),
            "a.md\\u{a}error [ADR001] x"
        );
    }

    #[test]
    fn escapes_terminal_sequences_but_keeps_layout() {
        assert_eq!(terminal_safe("plain\ttext\n"), "plain\ttext\n");
        assert_eq!(terminal_safe("\u{1b}[31mred"), "\\u{1b}[31mred");
        assert_eq!(terminal_safe("a\rb\u{9b}c"), "a\\u{d}b\\u{9b}c");
    }
}
