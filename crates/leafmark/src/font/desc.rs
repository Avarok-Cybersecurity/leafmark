//! Font dictionary → [`Font`]: name, style flags, metrics, then the simple or composite tables.
//! The style and metric rules were measured against the reference (see `docs/design/10-extraction.md`).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use hayro_syntax::object::{Dict, Name, Rect, Stream};

use super::embedded::{Kind, Program};
use super::{std14, strip_subset, Font};
use crate::stext::model::font_flags as ff;

/// Facts from the FontDescriptor and the embedded program shared by both font kinds.
pub(super) struct Desc<'a> {
    pub flags: u32,
    pub program: Option<Program<'a>>,
    pub std14: Option<usize>,
    pub missing_width: f32,
    pub symbolic: bool,
}

fn name_str(d: &Dict<'_>, key: &[u8]) -> Option<String> {
    d.get::<Name<'_>>(key).map(|n| String::from(n.as_str()))
}

/// Descriptor flag bits (§9.8.2).
const FIXED: u32 = 1;
const SERIF: u32 = 1 << 1;
const SYMBOLIC: u32 = 1 << 2;
const ITALIC: u32 = 1 << 6;
const FORCE_BOLD: u32 = 1 << 18;

fn style_flags(base: &str, fd: Option<&Dict<'_>>, program: Option<&Program<'_>>) -> u32 {
    let fd_flags = fd.and_then(|d| d.get::<i64>(b"Flags")).unwrap_or(0) as u32;
    let angle = fd.and_then(|d| d.get::<f32>(b"ItalicAngle")).unwrap_or(0.0);
    let weight = fd.and_then(|d| d.get::<f32>(b"FontWeight")).unwrap_or(0.0);
    let t1 = program.and_then(Program::type1_info).unwrap_or_default();
    let lower = base.to_ascii_lowercase();
    let std = std14::lookup(base).map(std14::name).unwrap_or("");
    let mut f = 0;
    if fd_flags & ITALIC != 0
        || angle != 0.0
        || t1.italic
        || lower.contains("italic")
        || lower.contains("oblique")
    {
        f |= ff::ITALIC;
    }
    if fd_flags & FORCE_BOLD != 0
        || weight >= 700.0
        || t1.bold
        || ["bold", "black", "heavy"].iter().any(|w| lower.contains(w))
    {
        f |= ff::BOLD;
    }
    let serif = match program.map(|p| p.kind) {
        Some(Kind::Type1 | Kind::Cff) => true,
        Some(Kind::TrueType | Kind::OpenType) => fd.is_none() || fd_flags & SERIF != 0,
        None => std.starts_with("Times") || fd_flags & SERIF != 0,
    };
    if serif {
        f |= ff::SERIF;
    }
    if fd_flags & FIXED != 0 || t1.fixed || std.starts_with("Courier") {
        f |= ff::MONOSPACED;
    }
    f
}

pub(super) fn read_desc<'a>(fd: Option<&Dict<'a>>, base: &str) -> Desc<'a> {
    let fd_flags = fd.and_then(|d| d.get::<i64>(b"Flags")).unwrap_or(0) as u32;
    let program = fd.and_then(|d| {
        if let Some(s) = d.get::<Stream<'a>>(b"FontFile2") {
            return Program::truetype(s);
        }
        if let Some(s) = d.get::<Stream<'a>>(b"FontFile3") {
            return Program::font_file3(s);
        }
        d.get::<Stream<'a>>(b"FontFile").and_then(Program::type1)
    });
    let std = if program.is_none() {
        std14::lookup(base)
    } else {
        None
    };
    Desc {
        flags: style_flags(base, fd, program.as_ref()),
        program,
        std14: std,
        missing_width: fd
            .and_then(|d| d.get::<f32>(b"MissingWidth"))
            .unwrap_or(0.0)
            / 1000.0,
        symbolic: fd_flags & SYMBOLIC != 0,
    }
}

/// Ascender/descender (em) as reported: the descriptor's Ascent/Descent, else (embedded) its
/// FontBBox or the program's; the standard-14 (or substitute) values otherwise.
pub(super) fn metrics(d: &Desc<'_>, fd: Option<&Dict<'_>>) -> (f32, f32) {
    if let Some(fd) = fd {
        let a = fd.get::<f32>(b"Ascent").unwrap_or(0.0) / 1000.0;
        let b = fd.get::<f32>(b"Descent").unwrap_or(0.0) / 1000.0;
        if a > b && a > 0.0 {
            return (a, b);
        }
    }
    if d.program.is_some() {
        if let Some(fd) = fd {
            if let Some(r) = fd.get::<Rect>(b"FontBBox") {
                let (lo, hi) = (
                    r.y0.min(r.y1) as f32 / 1000.0,
                    r.y0.max(r.y1) as f32 / 1000.0,
                );
                if hi > lo {
                    return (hi, lo);
                }
            }
        }
        if let Some(m) = d.program.as_ref().and_then(Program::ascent_descent) {
            return m;
        }
    }
    if let Some(i) = d.std14 {
        return std14::ascender_descender(i);
    }
    let serif = d.flags & ff::SERIF != 0;
    let mono = d.flags & ff::MONOSPACED != 0;
    let fam = if mono {
        "Courier"
    } else if serif {
        "Times"
    } else {
        "Helvetica"
    };
    let style = match (d.flags & ff::BOLD != 0, d.flags & ff::ITALIC != 0) {
        (false, false) => "",
        (true, false) => ",Bold",
        (false, true) => ",Italic",
        (true, true) => ",BoldItalic",
    };
    let i = std14::lookup(&format!("{fam}{style}")).unwrap_or(4);
    std14::ascender_descender(i)
}

/// Loads a font dictionary. `id` names unnamed Type 3 fonts. Problems found are counted in
/// `warnings`; a font always results (viewers draw something for broken fonts too).
pub fn load_font(dict: &Dict<'_>, id: Option<(i32, i32)>, warnings: &mut Vec<String>) -> Font {
    let subtype = name_str(dict, b"Subtype").unwrap_or_default();
    let base = name_str(dict, b"BaseFont").unwrap_or_default();
    if subtype == "Type0" {
        return super::composite::load(dict, &base, warnings);
    }
    if subtype == "Type3" {
        let display: Arc<str> = match name_str(dict, b"Name") {
            Some(n) => Arc::from(n),
            None => {
                let (n, g) = id.unwrap_or((0, 0));
                Arc::from(format!("Type3 ({n} {g} R)"))
            }
        };
        return super::simple::load(dict, display, &base, true, warnings);
    }
    super::simple::load(dict, Arc::from(strip_subset(&base)), &base, false, warnings)
}
