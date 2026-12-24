//! Type 1 programs: FontInfo facts and the cleartext `/Encoding`.

use alloc::string::String;
use alloc::vec::Vec;

use super::{Kind, Program};

/// FontInfo facts of a Type 1 program's cleartext part.
#[derive(Debug, Clone, Default)]
pub(in crate::font) struct Type1Info {
    pub bold: bool,
    pub fixed: bool,
    pub italic: bool,
}

fn ps_value<'d>(head: &'d str, key: &str) -> Option<&'d str> {
    let i = head.find(key)? + key.len();
    let rest = head[i..].trim_start();
    let rest = rest.strip_prefix('(').unwrap_or(rest);
    let end = rest.find([')', ' ', '\n', '\r', '/']).unwrap_or(rest.len());
    Some(&rest[..end])
}

impl Program<'_> {
    /// `/Weight`, `/isFixedPitch`, `/ItalicAngle` from a Type 1 program's FontInfo.
    pub fn type1_info(&self) -> Option<Type1Info> {
        if self.kind != Kind::Type1 {
            return None;
        }
        let head = &self.data[..self.data.len().min(4096)];
        let head = core::str::from_utf8(head)
            .unwrap_or_else(|e| core::str::from_utf8(&head[..e.valid_up_to()]).unwrap_or(""));
        let weight = ps_value(head, "/Weight").unwrap_or("");
        Some(Type1Info {
            bold: ["Bold", "Black", "Heavy"]
                .iter()
                .any(|w| weight.contains(w)),
            fixed: ps_value(head, "/isFixedPitch") == Some("true"),
            italic: ps_value(head, "/ItalicAngle")
                .and_then(|v| v.parse::<f32>().ok())
                .is_some_and(|a| a != 0.0),
        })
    }
}

/// `dup <code> /<name> put` entries of a Type 1 program's cleartext `/Encoding`; `None` for
/// `StandardEncoding`.
pub(super) fn type1_encoding(data: &[u8]) -> Option<Vec<(u8, String)>> {
    let start = data.windows(9).position(|w| w == b"/Encoding")?;
    let rest = &data[start + 9..data.len().min(start + 40_000)];
    let head = &rest[..rest.len().min(40)];
    if head.windows(16).any(|w| w == b"StandardEncoding") {
        return None;
    }
    let end = rest
        .windows(9)
        .position(|w| w == b"readonly " || w == b"readonly\n")
        .unwrap_or(rest.len());
    let body = core::str::from_utf8(&rest[..end]).ok().or_else(|| {
        let valid = core::str::from_utf8(&rest[..end]).err()?.valid_up_to();
        core::str::from_utf8(&rest[..valid]).ok()
    })?;
    let mut out = Vec::new();
    let mut toks = body.split_ascii_whitespace();
    while let Some(t) = toks.next() {
        if t != "dup" {
            continue;
        }
        let (Some(c), Some(n)) = (toks.next(), toks.next()) else {
            break;
        };
        if let (Ok(code), Some(name)) = (c.parse::<u8>(), n.strip_prefix('/')) {
            out.push((code, String::from(name)));
        }
    }
    Some(out)
}
