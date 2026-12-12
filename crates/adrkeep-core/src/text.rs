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

fn needs_escape(c: char) -> bool {
    c.is_control() && c != '\n' && c != '\t'
}

#[cfg(test)]
mod tests {
    use super::terminal_safe;

    #[test]
    fn escapes_terminal_sequences_but_keeps_layout() {
        assert_eq!(terminal_safe("plain\ttext\n"), "plain\ttext\n");
        assert_eq!(terminal_safe("\u{1b}[31mred"), "\\u{1b}[31mred");
        assert_eq!(terminal_safe("a\rb\u{9b}c"), "a\\u{d}b\\u{9b}c");
    }
}
