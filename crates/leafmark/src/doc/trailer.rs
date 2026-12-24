//! Locating trailer entries (`/Info`, `/Encrypt`) that the syntax layer does not expose:
//! read the last trailer (classic or cross-reference stream) at `startxref`, with a backwards
//! search for `trailer` as the fallback for damaged files.

use hayro_syntax::object::{Dict, FromBytes, ObjRef};

pub(crate) fn rfind(h: &[u8], n: &[u8]) -> Option<usize> {
    memchr::memmem::rfind(h, n)
}

pub(crate) fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    memchr::memmem::find(h, n)
}

fn skip_ws(d: &[u8], mut i: usize) -> usize {
    while i < d.len() && matches!(d[i], b' ' | b'\n' | b'\r' | b'\t' | b'\x0c' | b'\0') {
        i += 1;
    }
    i
}

fn number(d: &[u8], i: usize) -> Option<(u64, usize)> {
    let mut j = i;
    let mut v = 0u64;
    while j < d.len() && d[j].is_ascii_digit() {
        v = v.checked_mul(10)?.checked_add((d[j] - b'0') as u64)?;
        j += 1;
    }
    (j > i).then_some((v, j))
}

/// The trailer dictionaries from the last one backwards through `/Prev` (at most 32).
pub fn trailers(data: &[u8]) -> alloc::vec::Vec<Dict<'_>> {
    let mut out = alloc::vec::Vec::new();
    let tail_start = data.len().saturating_sub(2048);
    let mut offset = rfind(&data[tail_start..], b"startxref")
        .and_then(|p| number(data, skip_ws(data, tail_start + p + 9)))
        .map(|(v, _)| v as usize);
    while let Some(off) = offset.filter(|&o| o < data.len()) {
        let Some(d) = dict_at(data, off) else { break };
        offset = d
            .get::<i64>(b"Prev")
            .map(|p| p.max(0) as usize)
            .filter(|&p| p != off);
        out.push(d);
        if out.len() >= 32 {
            break;
        }
    }
    if out.is_empty() {
        if let Some(t) = rfind(data, b"trailer") {
            if let Some(d) = Dict::from_bytes(&data[skip_ws(data, t + 7)..]) {
                out.push(d);
            }
        }
    }
    out
}

fn dict_at(data: &[u8], off: usize) -> Option<Dict<'_>> {
    let at = &data[off..];
    if at.starts_with(b"xref") {
        let t = match skip_subsections(at) {
            Some(t) => t,
            None => find(&at[..at.len().min(1 << 26)], b"trailer")?,
        };
        return Dict::from_bytes(&at[skip_ws(at, t + 7)..]);
    }
    let open = find(&at[..at.len().min(256)], b"<<")?;
    Dict::from_bytes(&at[open..])
}

/// Offset of `trailer` after a well-formed classic table: jumps over each subsection's
/// 20-byte entries instead of scanning them. `None` when the layout is irregular.
fn skip_subsections(at: &[u8]) -> Option<usize> {
    let mut i = 4;
    loop {
        i = skip_ws(at, i);
        if at[i..].starts_with(b"trailer") {
            return Some(i);
        }
        let (_, j) = number(at, i)?;
        let j = skip_ws(at, j);
        let (n, j) = number(at, j)?;
        let mut k = j;
        while matches!(at.get(k), Some(b' ' | b'\r' | b'\n')) && k < j + 3 {
            k += 1;
        }
        i = k.checked_add(usize::try_from(n).ok()?.checked_mul(20)?)?;
        if i > at.len() {
            return None;
        }
        let entry_end = at.get(i.checked_sub(1)?)?;
        if !matches!(entry_end, b'\n' | b'\r') {
            return None;
        }
    }
}

/// The first `key` reference found in the trailer chain.
pub fn trailer_ref(data: &[u8], key: &[u8]) -> Option<ObjRef> {
    trailers(data).iter().find_map(|d| d.get_ref(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(eol: &str) -> alloc::string::String {
        let e = |o: u32| alloc::format!("{o:010} 00000 n{eol}");
        alloc::format!(
            "xref\n0 2\n{}{}5 1\r\n{}trailer\n<< /Size 6 /Root 1 0 R >>\n",
            e(0),
            e(9),
            e(77)
        )
    }

    #[test]
    fn subsections_are_jumped_to_the_trailer() {
        let t = table(" \n");
        let at = skip_subsections(t.as_bytes()).unwrap();
        assert!(t[at..].starts_with("trailer"));
        assert_eq!(
            dict_at(t.as_bytes(), 0).unwrap().get::<i64>(b"Size"),
            Some(6)
        );
    }

    #[test]
    fn irregular_entries_fall_back_to_the_scan() {
        let t = table("\n");
        assert_eq!(skip_subsections(t.as_bytes()), None);
        assert_eq!(
            dict_at(t.as_bytes(), 0).unwrap().get::<i64>(b"Size"),
            Some(6)
        );
    }
}
