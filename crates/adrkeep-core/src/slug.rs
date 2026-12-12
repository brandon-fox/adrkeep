//! Deterministic Unicode-safe ADR filename slugification.
//!
//! Converts free-form ADR titles into strictly lowercase ASCII kebab-case slugs
//! (`[a-z0-9-]+`) that remain idempotent (`slugify(&slugify(x)) == slugify(x)`)
//! and match legacy `pyadr` / MADR filename expectations.

use unicode_normalization::UnicodeNormalization;

/// Converts an arbitrary ADR title into a deterministic ASCII kebab-case slug
/// compatible with `pyadr` / MADR filenames.
///
/// Applies NFKD decomposition so accented Latin letters (e.g. `Café`) fold to
/// their ASCII base characters while stripping combining diacritic marks rather
/// than splitting words on accents.
pub fn slugify(title: &str) -> String {
    kebab(&transliterate(
        &transliterate_non_latin(title).nfkd().collect::<String>(),
    ))
}

/// The slug adrkeep wrote before non-Latin transliteration: non-Latin letters were dropped.
/// Kept only so records named that way still match their titles.
fn legacy_slugify(title: &str) -> String {
    kebab(&title.nfkd().collect::<String>())
}

fn kebab(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_hyphen = true; // suppresses leading hyphens

    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_hyphen = false;
        } else if !prev_hyphen {
            // Preserve combining diacritics safely by ignoring non-ASCII mark chars
            // without injecting hyphens inside decomposed characters.
            if !unicode_normalization::char::is_combining_mark(ch) {
                out.push('-');
                prev_hyphen = true;
            }
        }
    }

    while out.ends_with('-') {
        out.pop();
    }

    out
}

/// Strips a leading numbering prefix such as `ADR-0001:`, `ADR 12 -` or `1.` (adr-tools) from
/// an H1 title. Returns `title` unchanged when there is no prefix or nothing would remain.
pub fn strip_title_number_prefix(title: &str) -> &str {
    let trimmed = title.trim_start();
    let after_adr = trimmed
        .get(..3)
        .filter(|head| head.eq_ignore_ascii_case("adr"))
        .map(|_| trimmed[3..].trim_start_matches(['-', '_', ' ']))
        .unwrap_or(trimmed);
    let digits = after_adr.len()
        - after_adr
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .len();
    if digits == 0 {
        return title;
    }
    let rest = &after_adr[digits..];
    let sep = rest.trim_start_matches([' ', '.', ':', ')', '-', '\u{2013}', '\u{2014}']);
    // Require a separator so a title like "2FA rollout" or "ADR123abc" is left alone.
    if sep.len() == rest.len() || sep.trim().is_empty() {
        return title;
    }
    // Without an "ADR" prefix the number must be clearly a record number ("1. X", "0007 - X"):
    // "24-hour retention" and "2024 roadmap" keep their numbers.
    let has_adr_prefix = after_adr.len() != trimmed.len();
    let delimited = rest.starts_with(['.', ':', ')'])
        || rest.trim_start().starts_with(['-', '\u{2013}', '\u{2014}']) && rest.starts_with(' ');
    if !has_adr_prefix && !delimited {
        return title;
    }
    sep.trim_start()
}

/// Longest slug adrkeep writes into a filename, so long titles never hit `ENAMETOOLONG`.
pub const MAX_FILENAME_SLUG_LEN: usize = 80;

/// Shortens `slug` to at most [`MAX_FILENAME_SLUG_LEN`] bytes, cutting at a word boundary.
pub fn cap_slug(slug: &str) -> String {
    if slug.len() <= MAX_FILENAME_SLUG_LEN {
        return slug.to_string();
    }
    let head = &slug[..MAX_FILENAME_SLUG_LEN];
    let cut = match head.rfind('-') {
        Some(pos) if pos > 0 => &head[..pos],
        _ => head,
    };
    cut.trim_end_matches('-').to_string()
}

/// Filename slug for a new record titled `title`: [`slugify`] capped by [`cap_slug`].
pub fn filename_slug(title: &str) -> String {
    cap_slug(&slugify(title))
}

/// The slug a filename should carry for `title`: numbering prefixes are ignored and the
/// result is capped like [`filename_slug`].
pub fn title_slug(title: &str) -> String {
    filename_slug(strip_title_number_prefix(title))
}

/// Returns `true` when `slug` matches `title`, with or without its numbering prefix, capped
/// or (for files written before the cap) in full.
pub fn slug_matches_title(slug: &str, title: &str) -> bool {
    let bare = strip_title_number_prefix(title);
    slug == title_slug(title)
        || slug == filename_slug(title)
        || slug == slugify(title)
        || slug == slugify(bare)
        || slug == legacy_slugify(title)
        || slug == legacy_slugify(bare)
}

/// Transliterates non-Latin letters on the composed (NFC) text, before NFKD would split a
/// letter such as `が` into `か` plus a voicing mark and lose the voicing (`ga` would become
/// `ka`). Latin letters are left for NFKD, which folds their accents.
fn transliterate_non_latin(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    for ch in title.nfc() {
        // The katakana length mark has no sound of its own; unidecode drops it.
        if ch == '\u{30fc}' {
            continue;
        }
        let latin = ch.nfkd().next().is_some_and(|base| base.is_ascii())
            || matches!(
                ch,
                'ß' | 'ẞ'
                    | 'ø'
                    | 'Ø'
                    | 'ł'
                    | 'Ł'
                    | 'ı'
                    | 'æ'
                    | 'Æ'
                    | 'œ'
                    | 'Œ'
                    | 'đ'
                    | 'Đ'
                    | 'ð'
                    | 'Ð'
                    | 'þ'
                    | 'Þ'
            );
        if ch.is_ascii() || latin || !ch.is_alphabetic() {
            out.push(ch);
        } else {
            match deunicode::deunicode_char(ch) {
                Some(ascii) if !ascii.is_empty() => out.push_str(ascii),
                _ => out.push(ch),
            }
        }
    }
    out
}

/// Spells Latin letters that NFKD leaves undecomposed the way `unidecode`
/// (behind `pyadr`'s `python-slugify`) does, so slugs match pyadr filenames.
/// Other non-Latin letters (CJK, Cyrillic, Greek, ...) are transliterated with `deunicode`,
/// which follows the same tables as `unidecode`.
fn transliterate(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    for ch in title.chars() {
        match ch {
            'ß' | 'ẞ' => out.push_str("ss"),
            'ø' | 'Ø' => out.push('o'),
            'ł' | 'Ł' => out.push('l'),
            'ı' => out.push('i'),
            'æ' | 'Æ' => out.push_str("ae"),
            'œ' | 'Œ' => out.push_str("oe"),
            'đ' | 'Đ' | 'ð' | 'Ð' => out.push('d'),
            'þ' | 'Þ' => out.push_str("th"),
            c if !c.is_ascii() && c.is_alphabetic() => match deunicode::deunicode_char(c) {
                Some(ascii) if !ascii.is_empty() => out.push_str(ascii),
                _ => out.push(c),
            },
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{
        cap_slug, filename_slug, slug_matches_title, slugify, strip_title_number_prefix,
        title_slug, MAX_FILENAME_SLUG_LEN,
    };

    // Issue #73: long titles produce bounded filenames, cut on a word boundary.
    #[test]
    fn filename_slugs_are_capped_on_word_boundaries() {
        let long = "word ".repeat(10_000);
        let slug = filename_slug(&long);
        assert!(slug.len() <= MAX_FILENAME_SLUG_LEN, "{}", slug.len());
        assert!(slug.starts_with("word-word") && !slug.ends_with('-'));
        assert_eq!(cap_slug(&"a".repeat(200)).len(), MAX_FILENAME_SLUG_LEN);
        assert_eq!(cap_slug("short-slug"), "short-slug");
        assert!(slug_matches_title(&slug, &long));
        assert!(slug_matches_title(&slugify(&long), &long));
    }
    use proptest::prelude::*;

    // Issue #149: non-Latin scripts transliterate like python-slugify instead of vanishing.
    #[test]
    fn slugify_transliterates_non_latin_scripts_like_pyadr() {
        assert_eq!(slugify("数据库选择"), "shu-ju-ku-xuan-ze");
        assert_eq!(slugify("Привет мир"), "privet-mir");
        assert_eq!(slugify("Ελληνικά test"), "ellenika-test");
        assert_eq!(slugify("🚀 Launch"), "launch");
        assert_eq!(slugify("\u{304c}"), "ga", "composed voiced kana");
        assert_eq!(slugify("\u{304b}\u{3099}"), "ga", "decomposed voiced kana");
        assert_eq!(slugify("Café 東京"), "cafe-dong-jing");
        assert_eq!(slugify("データ"), "deta");
    }

    // Issue #148: numbering prefixes in H1 titles are not part of the filename slug.
    #[test]
    fn title_number_prefixes_are_ignored_for_slugs() {
        assert_eq!(strip_title_number_prefix("ADR-0001: Use X"), "Use X");
        assert_eq!(strip_title_number_prefix("adr 12 - Use X"), "Use X");
        assert_eq!(strip_title_number_prefix("1. Use X"), "Use X");
        assert_eq!(strip_title_number_prefix("0007 \u{2014} Use X"), "Use X");
        assert_eq!(strip_title_number_prefix("2FA rollout"), "2FA rollout");
        assert_eq!(strip_title_number_prefix("ADR123abc"), "ADR123abc");
        assert_eq!(strip_title_number_prefix("42"), "42");
        assert_eq!(
            strip_title_number_prefix("24-hour retention"),
            "24-hour retention"
        );
        assert_eq!(strip_title_number_prefix("2024 roadmap"), "2024 roadmap");
        assert_eq!(strip_title_number_prefix("12) Use X"), "Use X");
        assert_eq!(strip_title_number_prefix("ADR-7 Use X"), "Use X");
        assert_eq!(strip_title_number_prefix("Use X"), "Use X");
        assert_eq!(title_slug("ADR-0001: Use X"), "use-x");
        assert!(slug_matches_title("use-x", "ADR-0001: Use X"));
        assert!(slug_matches_title("adr-0001-use-x", "ADR-0001: Use X"));
        assert!(!slug_matches_title("use-y", "ADR-0001: Use X"));
        // Files named before transliteration (non-Latin letters dropped) still match.
        assert!(slug_matches_title("cafe", "Café 東京"));
        assert!(slug_matches_title("cafe-dong-jing", "Café 東京"));
        // A full-length, prefix-stripped slug written before the length cap still matches.
        let long = format!("ADR-0001: {}", "word ".repeat(30));
        assert!(slug_matches_title(
            &slugify(strip_title_number_prefix(&long)),
            &long
        ));
    }

    #[test]
    fn slugify_handles_standard_adr_titles() {
        assert_eq!(
            slugify("Use Idempotency Keys & Async Backoff!"),
            "use-idempotency-keys-async-backoff"
        );
        assert_eq!(slugify("Café API v2 — Deprecate"), "cafe-api-v2-deprecate");
        assert_eq!(slugify("  ---Hello___World---  "), "hello-world");
    }

    // Issue #7: letters with no NFKD decomposition must transliterate the way
    // pyadr's python-slugify does, so existing pyadr filenames stay stable.
    #[test]
    fn slugify_transliterates_non_decomposing_latin_letters() {
        assert_eq!(slugify("Straße Øl"), "strasse-ol");
        assert_eq!(slugify("Łódź Æther Œuvre"), "lodz-aether-oeuvre");
        assert_eq!(slugify("Þing Ðoor đ"), "thing-door-d");
        assert_eq!(slugify("Kırık"), "kirik");
        assert_eq!(slugify("GROẞ"), "gross");
        // Precomposed ǿ (U+01FF) and its decomposed form both reach `o`.
        assert_eq!(slugify("S\u{01FF}l"), "sol");
        assert_eq!(slugify("S\u{00F8}\u{0301}l"), "sol");
    }

    proptest! {
        #[test]
        fn slugify_is_idempotent_and_strict_ascii_kebab(input in ".*") {
            let s1 = slugify(&input);
            let s2 = slugify(&s1);
            prop_assert_eq!(&s1, &s2);
            prop_assert!(!s1.starts_with('-'));
            prop_assert!(!s1.ends_with('-'));
            prop_assert!(!s1.contains("--"));
            prop_assert!(s1.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
        }
    }
}
