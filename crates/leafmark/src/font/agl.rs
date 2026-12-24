//! Glyph names to Unicode: the Adobe Glyph List (spec 07 §5), a supplement of TeX names, and
//! the name forms the reference accepts (measured black-box; they differ from the AGL
//! specification): text after `.` is dropped; a name with `_` maps by its first component
//! unless the whole name is listed (the `f_f` ligatures); `uniXXXX` takes exactly four hex
//! digits of either case; `uX…` one to six; `aNN…` is a decimal and `GXX…` a hex code.

use alloc::string::String;

include!(concat!(env!("OUT_DIR"), "/agl_table.rs"));

fn table_lookup(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    table
        .binary_search_by(|(n, _)| (*n).cmp(name))
        .ok()
        .map(|i| table[i].1)
}

fn scalar(v: u32) -> Option<char> {
    if (0xD800..0xE000).contains(&v) {
        return None;
    }
    char::from_u32(v)
}

fn radix(digits: &str, r: u32) -> Option<char> {
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(r)) {
        return None;
    }
    u32::from_str_radix(digits, r).ok().and_then(scalar)
}

fn listed(name: &str, zapf: bool) -> Option<&'static str> {
    zapf.then(|| table_lookup(ZAPF, name))
        .flatten()
        .or_else(|| table_lookup(AGL, name))
        .or_else(|| table_lookup(SUPPLEMENT, name))
}

fn numeric(name: &str) -> Option<char> {
    if let Some(h) = name.strip_prefix("uni") {
        return if h.len() == 4 { radix(h, 16) } else { None };
    }
    if let Some(h) = name.strip_prefix('u') {
        return if (1..=6).contains(&h.len()) {
            radix(h, 16)
        } else {
            None
        };
    }
    if let Some(d) = name.strip_prefix('a') {
        return if d.len() >= 2 { radix(d, 10) } else { None };
    }
    if let Some(h) = name.strip_prefix('G') {
        return if h.len() >= 2 { radix(h, 16) } else { None };
    }
    None
}

/// Append the Unicode value of glyph `name` to `out`. Returns false (and appends nothing) when
/// the name means nothing. `zapf` selects the ZapfDingbats list first.
pub fn glyph_name_to_unicode(name: &str, zapf: bool, out: &mut String) -> bool {
    let base = name.split('.').next().unwrap_or("");
    if base.is_empty() {
        return false;
    }
    let first = base.split('_').next().unwrap_or(base);
    if let Some(v) = listed(base, zapf).or_else(|| listed(first, zapf)) {
        out.push_str(v);
        return true;
    }
    match numeric(first) {
        Some(c) => {
            out.push(c);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(n: &str) -> String {
        let mut s = String::new();
        glyph_name_to_unicode(n, false, &mut s);
        s
    }

    #[test]
    fn listed_names() {
        assert_eq!(map("A"), "A");
        assert_eq!(map("fi"), "\u{FB01}");
        assert_eq!(map("Delta"), "\u{2206}", "first line of the list wins");
        assert_eq!(map("bardbl"), "\u{2225}", "supplement");
        assert_eq!(map("f_f_i"), "\u{FB03}", "listed ligature");
        let mut z = String::new();
        assert!(glyph_name_to_unicode("a20", true, &mut z));
        assert_eq!(z, "\u{2714}");
    }

    #[test]
    fn name_forms() {
        assert_eq!(map("uni0416"), "Ж");
        assert_eq!(map("uni00e9"), "é");
        assert_eq!(map("uni00660069"), "", "only four digits");
        assert_eq!(map("u1F600"), "\u{1F600}");
        assert_eq!(map("u004"), "\u{4}");
        assert_eq!(map("a.sc"), "a");
        assert_eq!(map("T_h"), "T", "first component");
        assert_eq!(map("foo_A"), "");
        assert_eq!(map("a65"), "A");
        assert_eq!(map("a9"), "");
        assert_eq!(map("G41"), "A");
        assert_eq!(map("g65"), "");
        assert_eq!(map("uniD800"), "", "surrogates are refused");
    }
}
