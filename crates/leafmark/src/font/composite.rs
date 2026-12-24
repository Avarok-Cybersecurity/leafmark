//! Composite (Type 0) fonts: CMap codes → CIDs, `/W` widths, Unicode from ToUnicode or the
//! embedded program (CIDToGIDMap + cmap).

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use hayro_syntax::object::{Array, Dict, Name, Object, Stream};

use super::cmap::{parse_encoding, parse_to_unicode, EncodingCMap};
use super::desc::{metrics, read_desc};
use super::uni::{Uni, UniPool};
use super::{strip_subset, Composite, Encoding, Font};

fn encoding_cmap(dict: &Dict<'_>, warnings: &mut Vec<String>) -> EncodingCMap {
    match dict.get::<Object<'_>>(b"Encoding") {
        Some(Object::Name(n)) => {
            let v = n.as_str().ends_with("-V");
            if !n.as_str().starts_with("Identity") {
                warnings.push(alloc::format!(
                    "predefined CMap {} read as Identity",
                    n.as_str()
                ));
            }
            EncodingCMap::identity(v as u8)
        }
        Some(Object::Stream(s)) => {
            let mut c = s.decoded().map(|d| parse_encoding(&d)).unwrap_or_default();
            if c.codespace.is_empty() {
                c.codespace.push((2, 0, 0xFFFF));
            }
            if let Some(Object::Name(n)) = s.dict().get::<Object<'_>>(b"UseCMap") {
                c.usecmap = Some(String::from(n.as_str()));
            }
            c
        }
        _ => EncodingCMap::identity(0),
    }
}

fn widths(cid_font: &Dict<'_>) -> Vec<(u32, u32, f32)> {
    let mut out = Vec::new();
    let Some(w) = cid_font.get::<Array<'_>>(b"W") else {
        return out;
    };
    let items: Vec<Object<'_>> = w.iter::<Object<'_>>().collect();
    let mut i = 0;
    while i < items.len() {
        let Some(first) = items[i]
            .clone()
            .into_number()
            .map(|n| n.as_i64().max(0) as u32)
        else {
            i += 1;
            continue;
        };
        match items.get(i + 1) {
            Some(Object::Array(a)) => {
                for (k, v) in a.iter::<f32>().enumerate() {
                    let c = first + k as u32;
                    out.push((c, c, super::rounded_units(v)));
                }
                i += 2;
            }
            Some(o) => {
                let last = o
                    .clone()
                    .into_number()
                    .map_or(first, |n| n.as_i64().max(0) as u32);
                let v = items
                    .get(i + 2)
                    .and_then(|x| x.clone().into_f32())
                    .unwrap_or(0.0);
                out.push((first, last.max(first), super::rounded_units(v)));
                i += 3;
            }
            None => break,
        }
    }
    out.sort_by_key(|r| r.0);
    out
}

pub(super) fn load(dict: &Dict<'_>, base: &str, warnings: &mut Vec<String>) -> Font {
    let cid_font = dict
        .get::<Array<'_>>(b"DescendantFonts")
        .and_then(|a| a.iter::<Dict<'_>>().next())
        .unwrap_or_default();
    let fd = cid_font.get::<Dict<'_>>(b"FontDescriptor");
    let d = read_desc(fd.as_ref(), base);
    let cmap = encoding_cmap(dict, warnings);
    let mut pool = UniPool::default();
    let to_unicode = dict
        .get::<Stream<'_>>(b"ToUnicode")
        .and_then(|s| s.decoded().ok())
        .map(|data| {
            let (mut m, bad) = parse_to_unicode(&data);
            if bad > 0 {
                warnings.push(alloc::format!(
                    "ToUnicode of {base}: {bad} malformed entries"
                ));
            }
            core::mem::swap(&mut pool, &mut m.pool);
            m.pool = UniPool::default();
            m
        });
    let mut cid_uni = Vec::new();
    if let Some(p) = d.program.as_ref() {
        let rev = p.gid_to_unicode();
        if let Some(&max_gid) = rev.keys().next_back() {
            let map = cid_font
                .get::<Stream<'_>>(b"CIDToGIDMap")
                .and_then(|s| s.decoded().ok());
            match map {
                Some(m) => {
                    cid_uni = alloc::vec![Uni::None; m.len() / 2];
                    for (cid, g) in m.as_chunks::<2>().0.iter().enumerate() {
                        let gid = u16::from_be_bytes([g[0], g[1]]);
                        cid_uni[cid] = rev.get(&gid).map_or(Uni::None, |c| Uni::Char(*c));
                    }
                }
                None => {
                    cid_uni = alloc::vec![Uni::None; max_gid as usize + 1];
                    for (g, c) in rev {
                        cid_uni[g as usize] = Uni::Char(c);
                    }
                }
            }
        }
    }
    let dw = super::rounded_units(cid_font.get::<f32>(b"DW").unwrap_or(1000.0));
    let (ascender, descender) = metrics(&d, fd.as_ref());
    let wmode = cmap.wmode;
    let _ = cid_font.get::<Name<'_>>(b"Subtype");
    Font {
        name: Arc::from(strip_subset(base)),
        flags: d.flags,
        ascender,
        descender,
        wmode,
        font_matrix: [0.001, 0.0, 0.0, 0.001, 0.0, 0.0],
        is_type3: false,
        pool,
        enc: Encoding::Composite(Box::new(Composite {
            cmap,
            to_unicode,
            cid_uni,
            dw,
            widths: widths(&cid_font),
        })),
    }
}
