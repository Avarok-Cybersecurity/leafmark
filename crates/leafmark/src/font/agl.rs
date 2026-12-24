//! Glyph names to Unicode, per the Adobe Glyph List specification (spec 07 §5).

use alloc::string::String;

include!(concat!(env!("OUT_DIR"), "/agl_table.rs"));

fn table_lookup(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    table
        .binary_search_by(|(n, _)| (*n).cmp(name))
        .ok()
        .map(|i| table[i].1)
}

fn is_upper_hex(b: &[u8]) -> bool {
    b.iter()
        .all(|c| c.is_ascii_digit() || (b'A'..=b'F').contains(c))
}

fn scalar(v: u32) -> Option<char> {
    if (0xD800..0xE000).contains(&v) {
        return None;
    }
    char::from_u32(v)
}

/// Map one name component (no `.` or `_`) and append to `out`; false when it maps to nothing.
fn component(c: &str, zapf: bool, out: &mut String) -> bool {
    if zapf {
        if let Some(v) = table_lookup(ZAPF, c) {
            out.push_str(v);
            return true;
        }
    }
    if let Some(v) = table_lookup(AGL, c) {
        out.push_str(v);
        return true;
    }
    let b = c.as_bytes();
    if let Some(hex) = b.strip_prefix(b"uni") {
        if !hex.is_empty() && hex.len() % 4 == 0 && is_upper_hex(hex) {
            let start = out.len();
            for g in hex.chunks(4) {
                let v = u32::from_str_radix(core::str::from_utf8(g).unwrap_or("x"), 16).ok();
                match v.and_then(scalar) {
                    Some(ch) => out.push(ch),
                    None => {
                        out.truncate(start);
                        return false;
                    }
                }
            }
            return true;
        }
    }
    if let Some(hex) = b.strip_prefix(b"u") {
        if (4..=6).contains(&hex.len()) && is_upper_hex(hex) {
            let v = u32::from_str_radix(core::str::from_utf8(hex).unwrap_or("x"), 16).ok();
            if let Some(ch) = v.and_then(scalar) {
                out.push(ch);
                return true;
            }
        }
    }
    false
}

/// Append the Unicode value of glyph `name` to `out`. Returns false (and appends nothing) when
/// the name has no AGL interpretation. `zapf` selects the ZapfDingbats list first.
pub fn glyph_name_to_unicode(name: &str, zapf: bool, out: &mut String) -> bool {
    let base = name.split('.').next().unwrap_or("");
    if base.is_empty() {
        return false;
    }
    let start = out.len();
    let mut any = false;
    for part in base.split('_') {
        any |= component(part, zapf, out);
    }
    if !any {
        out.truncate(start);
    }
    any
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
    fn agl_rules() {
        assert_eq!(map("A"), "A");
        assert_eq!(map("fi"), "\u{FB01}");
        assert_eq!(map("uni0416"), "Ж");
        assert_eq!(map("uni00660069"), "fi");
        assert_eq!(map("u1F600"), "\u{1F600}");
        assert_eq!(map("a.sc"), "a");
        assert_eq!(map("f_f_i"), "ffi");
        assert_eq!(map("g65"), "");
        assert_eq!(map("uni00e9"), "", "lowercase hex is not AGL");
        assert_eq!(map("uniD800"), "", "surrogates are refused");
        let mut z = String::new();
        assert!(glyph_name_to_unicode("a20", true, &mut z));
        assert_eq!(z, "\u{2714}");
    }
}
