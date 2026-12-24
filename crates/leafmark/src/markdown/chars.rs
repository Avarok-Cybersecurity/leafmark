//! Character-level rules: what a character becomes in the output (A2.7, A2.9, A2.10) and the
//! bullet set (A4.1).

use alloc::string::String;

use super::presentation;

/// Python's `str.isspace` for one character (Unicode White_Space plus the ASCII separators
/// U+001C–U+001F that Python also treats as whitespace).
pub fn is_py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Append the output form of `c`: whitespace → one space (A2.7), ligatures and Arabic
/// presentation forms decomposed (A2.9); `unmapped` characters (CID/GID fallbacks) become
/// U+FFFD unless `use_glyphs` (A2.10). `\r` can never reach the output.
pub fn push_output_char(out: &mut String, c: char, unmapped: bool, use_glyphs: bool) {
    if unmapped && !use_glyphs && !is_py_space(c) {
        out.push('\u{FFFD}');
    } else if is_py_space(c) {
        out.push(' ');
    } else if let Some(s) = presentation::expand(c) {
        out.push_str(s);
    } else if c.is_control() {
        out.push('\u{FFFD}');
    } else {
        out.push(c);
    }
}

/// The reference's "white" characters (a span of only these takes no part in column boxes and
/// lines): C0 controls and space, NBSP, U+2000–U+200A, U+202F, U+205F, U+3000.
pub fn is_white(c: char) -> bool {
    matches!(c, '\0'..=' ' | '\u{a0}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

/// A4.1: the characters that make a list bullet when followed by a space.
pub fn is_bullet(c: char) -> bool {
    matches!(
        c,
        '*' | '-'
            | '>'
            | 'o'
            | '\u{B6}'
            | '\u{B7}'
            | '\u{2010}'..='\u{2015}'
            | '\u{2020}'..='\u{2022}'
            | '\u{2212}'
            | '\u{2219}'
            | '\u{25A0}'..='\u{25FF}'
            | '\u{F0A7}'
            | '\u{F0B7}'
            | '\u{FFFD}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(s: &str) -> String {
        let mut o = String::new();
        for c in s.chars() {
            push_output_char(&mut o, c, false, false);
        }
        o
    }

    #[test]
    fn ligatures_and_arabic_forms_expand() {
        assert_eq!(
            out("\u{FB01}nd \u{FB02}ow e\u{FB03}cient"),
            "find flow efficient"
        );
        assert_eq!(out("\u{FE8D}\u{FE8F}"), "\u{627}\u{628}");
    }

    #[test]
    fn unicode_spaces_become_spaces_and_zero_width_stays() {
        assert_eq!(out("a\u{A0}b\u{2009}c\u{200B}d"), "a b c\u{200B}d");
        assert_eq!(out("x\r\ny"), "x  y");
    }

    #[test]
    fn unmapped_becomes_replacement_unless_use_glyphs() {
        let mut o = String::new();
        push_output_char(&mut o, 'A', true, false);
        push_output_char(&mut o, 'A', true, true);
        assert_eq!(o, "\u{FFFD}A");
    }

    #[test]
    fn bullet_set_matches_the_spec() {
        for c in "*->o\u{B6}\u{B7}\u{2013}\u{2022}\u{2212}\u{25A0}\u{25CF}\u{F0B7}\u{FFFD}".chars()
        {
            assert!(is_bullet(c), "{c:?}");
        }
        for c in "+\u{2023}\u{2043}\u{2713}\u{27A2}\u{2192}\u{2666}\u{2027}a1".chars() {
            assert!(!is_bullet(c), "{c:?}");
        }
    }
}
