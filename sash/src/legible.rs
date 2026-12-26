//! Characters a reader cannot see for what they are.
//!
//! Three classes, each a published Unicode property rather than a list of
//! sash's own: control characters (general category `Cc`), invisible
//! characters (`Default_Ignorable_Code_Point`), and whitespace other than
//! the space (`White_Space`). The source-text rule (SB4081), the
//! executed-path rules (SB5117, SB5011) and every diagnostic that echoes a
//! command name or path read them from here, so the three agree on what is
//! "unseen".

use std::borrow::Cow;
use std::fmt::Write as _;

/// Why a character is not seen for what it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Class {
    /// General category `Cc`: TAB, LF, ESC, DEL, NEL, …
    Control,
    /// `Default_Ignorable_Code_Point`: rendered as nothing at all, including
    /// the bidirectional controls that reorder what is displayed.
    Ignorable,
    /// `White_Space` other than the space and the controls: NBSP, the
    /// typographic spaces, the line and paragraph separators.
    Whitespace,
}

impl Class {
    fn noun(self) -> &'static str {
        match self {
            Class::Control => "a control character",
            Class::Ignorable => "an invisible character",
            Class::Whitespace => "a whitespace character other than space",
        }
    }
}

/// `Default_Ignorable_Code_Point` (Unicode 15.0, `DerivedCoreProperties.txt`).
const DEFAULT_IGNORABLE: [(u32, u32); 17] = [
    (0x00AD, 0x00AD),
    (0x034F, 0x034F),
    (0x061C, 0x061C),
    (0x115F, 0x1160),
    (0x17B4, 0x17B5),
    (0x180B, 0x180F),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x206F),
    (0x3164, 0x3164),
    (0xFE00, 0xFE0F),
    (0xFEFF, 0xFEFF),
    (0xFFA0, 0xFFA0),
    (0xFFF0, 0xFFF8),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0000, 0xE0FFF),
];

/// The class `c` belongs to, or `None` for a character that is seen for what
/// it is. The space itself is seen; only its position can hide it, and that
/// is the caller's business.
pub(crate) fn classify(c: char) -> Option<Class> {
    if c.is_control() {
        return Some(Class::Control);
    }
    if is_default_ignorable(c) {
        return Some(Class::Ignorable);
    }
    (c.is_whitespace() && c != ' ').then_some(Class::Whitespace)
}

fn is_default_ignorable(c: char) -> bool {
    let v = u32::from(c);
    DEFAULT_IGNORABLE
        .iter()
        .any(|&(lo, hi)| (lo..=hi).contains(&v))
}

/// The first unseen character in `s`, with its class.
pub(crate) fn first_unseen(s: &str) -> Option<(char, Class)> {
    s.chars().find_map(|c| classify(c).map(|class| (c, class)))
}

/// `s` with every unseen character written as sash's `$'…'` escape for it —
/// `\uHHHH`, or `\UHHHHHHHH` beyond the Basic Multilingual Plane — so a
/// diagnostic shows what the raw text would hide, and cannot itself carry a
/// terminal control sequence.
pub(crate) fn escape(s: &str) -> Cow<'_, str> {
    if first_unseen(s).is_none() {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match classify(c) {
            Some(_) => push_escape(&mut out, c),
            None => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// `c` as its `$'…'` escape.
pub(crate) fn escape_char(c: char) -> String {
    let mut out = String::new();
    push_escape(&mut out, c);
    out
}

fn push_escape(out: &mut String, c: char) {
    let v = u32::from(c);
    // Writing to a `String` cannot fail.
    let _ = if v > 0xFFFF {
        write!(out, "\\U{v:08X}")
    } else {
        write!(out, "\\u{v:04X}")
    };
}

/// `c` named for a diagnostic: `U+00A0, a whitespace character other than
/// space`. A message names the character as well as escaping it, because a
/// name may hold a literal backslash-u of its own.
pub(crate) fn describe(c: char, class: Class) -> String {
    format!("U+{:04X}, {}", u32::from(c), class.noun())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The boundaries of every range, and the characters just outside them:
    /// an off-by-one in the table is otherwise invisible, which is the one
    /// failure this module exists to prevent.
    #[test]
    fn ignorable_ranges_are_inclusive_and_exact() {
        for &(lo, hi) in &DEFAULT_IGNORABLE {
            for v in [lo, hi] {
                let c = char::from_u32(v).unwrap();
                assert_eq!(classify(c), Some(Class::Ignorable), "U+{v:04X}");
            }
        }
        for v in [
            0x00AC, 0x00AE, 0x200A, 0x2010, 0x2029, 0x2070, 0xFEFE, 0xE1000,
        ] {
            let c = char::from_u32(v).unwrap();
            assert_ne!(classify(c), Some(Class::Ignorable), "U+{v:04X}");
        }
    }

    #[test]
    fn controls_win_over_whitespace_and_space_is_seen() {
        for c in ['\t', '\n', '\r', '\u{1b}', '\u{7f}', '\u{85}'] {
            assert_eq!(classify(c), Some(Class::Control), "{c:?}");
        }
        for c in ['\u{a0}', '\u{2003}', '\u{2028}', '\u{3000}'] {
            assert_eq!(classify(c), Some(Class::Whitespace), "{c:?}");
        }
        for c in [' ', 'a', 'é', '\u{1F600}', '\\'] {
            assert_eq!(classify(c), None, "{c:?}");
        }
    }

    #[test]
    fn escape_writes_sash_escapes_and_borrows_when_clean() {
        assert!(matches!(escape("/usr/bin/my tool"), Cow::Borrowed(_)));
        assert_eq!(escape("a\tb\u{a0}c"), "a\\u0009b\\u00A0c");
        assert_eq!(escape("\u{1b}[31m"), "\\u001B[31m");
        assert_eq!(escape("tag\u{E0041}"), "tag\\U000E0041");
        assert_eq!(
            describe('\u{202E}', Class::Ignorable),
            "U+202E, an invisible character"
        );
    }
}
