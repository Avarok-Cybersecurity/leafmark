//! Simple fonts (Type 1, MMType1, TrueType, Type 3): a 256-entry table of Unicode and width.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use hayro_syntax::object::{Array, Dict, Name, Object, Stream};

use super::cmap::parse_to_unicode;
use super::desc::{metrics, read_desc};
use super::embedded::Kind;
use super::encoding::BaseEncoding;
use super::uni::REPLACEMENT;
use super::uni::{Uni, UniPool};
use super::{agl, std14, Encoding, Font, SimpleEntry};

const NONE: &str = "";

/// Glyph names per code from `/Encoding` and the font's built-in encoding.
fn code_names(
    dict: &Dict<'_>,
    builtin: Option<Vec<(u8, String)>>,
    default: Option<BaseEncoding>,
) -> Vec<String> {
    let mut names: Vec<String> = (0..256).map(|_| String::new()).collect();
    let mut base = default;
    let mut diffs: Option<Array<'_>> = None;
    match dict.get::<Object<'_>>(b"Encoding") {
        Some(Object::Name(n)) => base = BaseEncoding::from_name(&n).or(base),
        Some(Object::Dict(d)) => {
            if let Some(b) = d.get::<Name<'_>>(b"BaseEncoding") {
                base = BaseEncoding::from_name(&b).or(base);
            }
            diffs = d.get::<Array<'_>>(b"Differences");
        }
        _ => {}
    }
    let explicit_base = matches!(dict.get::<Object<'_>>(b"Encoding"), Some(Object::Name(_)))
        || matches!(dict.get::<Dict<'_>>(b"Encoding"), Some(d) if d.contains_key(b"BaseEncoding"));
    match (builtin, explicit_base) {
        (Some(bi), false) => {
            for (c, n) in bi {
                names[c as usize] = n;
            }
        }
        _ => {
            if let Some(b) = base {
                for (c, slot) in names.iter_mut().enumerate() {
                    slot.push_str(b.name(c as u8));
                }
            }
        }
    }
    if let Some(d) = diffs {
        let mut code: usize = 0;
        for o in d.iter::<Object<'_>>() {
            match o {
                Object::Number(n) => code = n.as_i64().clamp(0, 256) as usize,
                Object::Name(n) => {
                    if code < 256 {
                        names[code] = String::from(n.as_str());
                    }
                    code += 1;
                }
                _ => {}
            }
        }
    }
    names
}

pub(super) fn load(
    dict: &Dict<'_>,
    display: Arc<str>,
    base: &str,
    is_type3: bool,
    warnings: &mut Vec<String>,
) -> Font {
    let fd = dict.get::<Dict<'_>>(b"FontDescriptor");
    let mut d = read_desc(fd.as_ref(), base);
    if is_type3 {
        d.flags = 0;
    }
    let font_matrix = if is_type3 {
        let mut m = [0.001, 0.0, 0.0, 0.001, 0.0, 0.0];
        if let Some(a) = dict.get::<Array<'_>>(b"FontMatrix") {
            for (i, v) in a.iter::<f32>().take(6).enumerate() {
                m[i] = v;
            }
        }
        m
    } else {
        [0.001, 0.0, 0.0, 0.001, 0.0, 0.0]
    };
    let std_builtin = d
        .std14
        .filter(|&i| i == std14::SYMBOL || i == std14::ZAPF)
        .map(|i| {
            let e = std14::builtin_encoding(i);
            (0..=255u8)
                .filter(|&c| !e[c as usize].is_empty())
                .map(|c| (c, String::from(e[c as usize])))
                .collect()
        });
    let builtin = std_builtin.or_else(|| d.program.as_ref().and_then(|p| p.code_names()));
    let is_tt = d
        .program
        .as_ref()
        .is_some_and(|p| matches!(p.kind, Kind::TrueType | Kind::OpenType));
    let default = if is_type3 || (is_tt && d.symbolic) {
        None
    } else {
        Some(BaseEncoding::Standard)
    };
    let names = code_names(dict, builtin, default);
    let zapf = d.std14 == Some(std14::ZAPF) || base.contains("Dingbats");

    let mut pool = UniPool::default();
    let mut table = Box::new([SimpleEntry::default(); 256]);
    let mut s = String::new();
    for (c, n) in names.iter().enumerate() {
        s.clear();
        if !n.is_empty() && agl::glyph_name_to_unicode(n, zapf, &mut s) {
            table[c].uni = pool.intern(&s);
        }
    }
    if let Some(p) = d.program.as_ref().filter(|_| is_tt) {
        let rev = p.gid_to_unicode();
        for c in 0..=255u8 {
            if table[c as usize].uni != Uni::None {
                continue;
            }
            if let Some(ch) = p.tt_code_to_gid(c).and_then(|g| rev.get(&g)) {
                table[c as usize].uni = Uni::Char(*ch);
            }
        }
    }
    if let Some(tu) = dict.get::<Stream<'_>>(b"ToUnicode") {
        if let Ok(data) = tu.decoded() {
            let (map, bad) = parse_to_unicode(&data);
            if bad > 0 {
                warnings.push(alloc::format!(
                    "ToUnicode of {display}: {bad} malformed entries"
                ));
            }
            for &(code, u) in map.entries.iter().filter(|e| e.0 < 256) {
                table[code as usize].uni = match u {
                    Uni::Pool(..) => pool.intern(map.pool.get(u)),
                    Uni::Char(REPLACEMENT) => Uni::None,
                    other => other,
                };
            }
        }
    }

    let first = dict.get::<i64>(b"FirstChar").unwrap_or(0).clamp(0, 255) as usize;
    let units = |w: f32| {
        if is_type3 {
            super::truncated_units(w * font_matrix[0] * 1000.0)
        } else {
            super::rounded_units(w)
        }
    };
    let widths: Vec<f32> = dict
        .get::<Array<'_>>(b"Widths")
        .map(|a| a.iter::<f32>().collect())
        .unwrap_or_default();
    for c in 0..256usize {
        let w = c
            .checked_sub(first)
            .and_then(|k| widths.get(k))
            .map(|&w| units(w));
        // Without /Widths a standard font measures the glyph by name, else the builtin
        // encoding's glyph at the code, else the space (measured); with /Widths, codes outside
        // them take MissingWidth.
        table[c].width = match (w, d.std14) {
            (Some(w), _) => w,
            (None, Some(i)) if widths.is_empty() => std14::width(i, names[c].as_str())
                .or_else(|| std14::width(i, std14::builtin_encoding(i)[c]))
                .or_else(|| std14::width(i, "space"))
                .map_or(d.missing_width, |w| w as f32 / 1000.0),
            (None, _) => d.missing_width,
        };
    }
    let _ = NONE;
    let (ascender, descender) = if is_type3 {
        super::type3::metrics(dict, &font_matrix)
    } else {
        metrics(&d, fd.as_ref())
    };
    Font {
        name: display,
        flags: d.flags,
        ascender,
        descender,
        wmode: 0,
        font_matrix,
        is_type3,
        pool,
        enc: Encoding::Simple(table),
    }
}
