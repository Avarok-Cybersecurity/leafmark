//! Font dictionary → [`Font`]: name, style flags, metrics, then the simple or composite tables.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use hayro_syntax::object::{Dict, Name, Stream};

use super::embedded::Program;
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

fn style_flags(base: &str, fd_flags: u32, weight: f32, std: Option<usize>) -> u32 {
    let lower = base.to_ascii_lowercase();
    let mut f = 0;
    if fd_flags & ITALIC != 0 || lower.contains("italic") || lower.contains("oblique") {
        f |= ff::ITALIC;
    }
    if fd_flags & FORCE_BOLD != 0
        || weight >= 700.0
        || ["bold", "black", "heavy", "semibold", "demi"]
            .iter()
            .any(|w| lower.contains(w))
    {
        f |= ff::BOLD;
    }
    if fd_flags & SERIF != 0 {
        f |= ff::SERIF;
    }
    if fd_flags & FIXED != 0 {
        f |= ff::MONOSPACED;
    }
    if let Some(i) = std {
        let n = std14::name(i);
        if n.starts_with("Times") {
            f |= ff::SERIF;
        }
        if n.starts_with("Courier") {
            f |= ff::MONOSPACED;
        }
    }
    f
}

pub(super) fn read_desc<'a>(font: &Dict<'a>, fd: Option<&Dict<'a>>, base: &str) -> Desc<'a> {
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
    let weight = fd.and_then(|d| d.get::<f32>(b"FontWeight")).unwrap_or(0.0);
    let _ = font;
    Desc {
        flags: style_flags(base, fd_flags, weight, std14::lookup(base)),
        program,
        std14: std,
        missing_width: fd
            .and_then(|d| d.get::<f32>(b"MissingWidth"))
            .unwrap_or(0.0)
            / 1000.0,
        symbolic: fd_flags & SYMBOLIC != 0,
    }
}

/// Ascender/descender (em): embedded program metrics, else the standard-14 (or substitute)
/// values PyMuPDF reports.
pub(super) fn metrics(d: &Desc<'_>, fd: Option<&Dict<'_>>) -> (f32, f32) {
    if let Some((a, b)) = d.program.as_ref().and_then(Program::ascent_descent) {
        return (a, b);
    }
    if let Some(i) = d.std14 {
        return std14::ascender_descender(i);
    }
    if d.program.is_some() {
        if let Some(fd) = fd {
            let a = fd.get::<f32>(b"Ascent").unwrap_or(0.0) / 1000.0;
            let b = fd.get::<f32>(b"Descent").unwrap_or(0.0) / 1000.0;
            if a > b && a > 0.0 {
                return (a, b.min(0.0));
            }
        }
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
    let is_type3 = subtype == "Type3";
    let display: Arc<str> = if is_type3 {
        let (n, g) = id.unwrap_or((0, 0));
        Arc::from(format!("Type3 ({n} {g} R)"))
    } else {
        Arc::from(strip_subset(&base))
    };
    super::simple::load(dict, display, &base, is_type3, warnings)
}
