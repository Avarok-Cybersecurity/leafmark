//! Fonts: building per-code Unicode and width tables once per font (ISO 32000-1 §9.5–§9.10).

pub mod agl;
pub mod cmap;
mod composite;
mod desc;
mod embedded;
pub mod encoding;
mod simple;
pub mod std14;
mod type3;
pub mod uni;

use alloc::boxed::Box;
use alloc::sync::Arc;

/// Fonts keyed by (object number, generation).
pub type FontCache = crate::cache::Cache<(u32, i32), Font>;
use cmap::{EncodingCMap, ToUnicode};
use uni::{Uni, UniPool};

/// One decoded character code.
#[derive(Debug, Clone, Copy)]
pub struct Glyph {
    /// The character code.
    pub code: u32,
    /// Unicode, when known.
    pub uni: Uni,
    /// Horizontal displacement in text space per unit font size (w0 / 1000 for most fonts).
    pub width: f32,
    /// The code is the single byte 32 (word spacing applies, §9.3.3).
    pub word_space: bool,
    /// Value to emit when Unicode is unknown and CIDs are requested (code or CID).
    pub fallback: u32,
}

/// Per-code data of a simple font.
#[derive(Debug, Clone, Copy, Default)]
pub struct SimpleEntry {
    /// Unicode.
    pub uni: Uni,
    /// w0 in text space per unit size.
    pub width: f32,
}

/// Tables of a composite (Type 0) font.
#[derive(Debug, Clone)]
pub struct Composite {
    pub(crate) cmap: EncodingCMap,
    pub(crate) to_unicode: Option<ToUnicode>,
    /// CID → Unicode recovered from the embedded program (dense by CID).
    pub(crate) cid_uni: alloc::vec::Vec<Uni>,
    pub(crate) dw: f32,
    /// Sorted (first CID, last CID, width/1000).
    pub(crate) widths: alloc::vec::Vec<(u32, u32, f32)>,
}

/// How codes map to glyphs.
#[derive(Debug, Clone)]
pub enum Encoding {
    /// One byte per code.
    Simple(Box<[SimpleEntry; 256]>),
    /// CMap-driven codes.
    Composite(Box<Composite>),
}

/// A loaded font, shared read-only between pages and threads.
#[derive(Debug, Clone)]
pub struct Font {
    /// Display name: BaseFont without subset prefix (`Type3 (n g R)` for unnamed Type 3).
    pub name: Arc<str>,
    /// `font_flags` bits (italic, serif, monospaced, bold).
    pub flags: u32,
    /// Ascender in em.
    pub ascender: f32,
    /// Descender in em (negative).
    pub descender: f32,
    /// 1 for vertical writing.
    pub wmode: u8,
    /// Type 3 FontMatrix (identity scale 0.001 otherwise), used for the glyph-space y extent.
    pub font_matrix: [f32; 6],
    /// Type 3 font.
    pub is_type3: bool,
    /// Pooled multi-scalar Unicode values.
    pub pool: UniPool,
    /// Code tables.
    pub enc: Encoding,
}

impl Font {
    /// Decodes `bytes` into glyphs.
    #[inline]
    pub fn decode(&self, bytes: &[u8], mut f: impl FnMut(Glyph)) {
        match &self.enc {
            Encoding::Simple(t) => {
                for &b in bytes {
                    let e = t[b as usize];
                    f(Glyph {
                        code: b as u32,
                        uni: e.uni,
                        width: e.width,
                        word_space: b == 32,
                        fallback: b as u32,
                    });
                }
            }
            Encoding::Composite(c) => {
                let mut rest = bytes;
                while !rest.is_empty() {
                    let (code, n) = c.cmap.next_code(rest);
                    rest = &rest[n..];
                    let cid = c.cmap.cid(code).unwrap_or(0);
                    let mut uni = c.to_unicode.as_ref().map_or(Uni::None, |t| t.get(code));
                    match uni {
                        // A ToUnicode U+FFFD means "unknown": no fallback to the font program.
                        Uni::Char(uni::REPLACEMENT) => uni = Uni::None,
                        Uni::None => uni = c.cid_uni.get(cid as usize).copied().unwrap_or_default(),
                        _ => {}
                    }
                    f(Glyph {
                        code,
                        uni,
                        width: c.width(cid),
                        word_space: n == 1 && code == 32,
                        fallback: cid,
                    });
                }
            }
        }
    }
}

impl Composite {
    fn width(&self, cid: u32) -> f32 {
        let i = self.widths.partition_point(|r| r.0 <= cid);
        match i.checked_sub(1).map(|k| self.widths[k]) {
            Some((_, last, w)) if cid <= last => w,
            _ => self.dw,
        }
    }
}

/// Strips a subset prefix `ABCDEF+`.
pub fn strip_subset(name: &str) -> &str {
    let b = name.as_bytes();
    if b.len() > 7 && b[6] == b'+' && b[..6].iter().all(u8::is_ascii_uppercase) {
        &name[7..]
    } else {
        name
    }
}

pub use desc::load_font;

/// A width in 1/1000 em, kept whole as the reference keeps it: rounded half up (`/Widths`,
/// `/W`, `/DW`; measured).
pub(crate) fn rounded_units(w: f32) -> f32 {
    libm::floorf(w + 0.5) / 1000.0
}

/// A width in 1/1000 em, truncated (`/MissingWidth` and Type 3 widths; measured).
pub(crate) fn truncated_units(w: f32) -> f32 {
    libm::truncf(w) / 1000.0
}
