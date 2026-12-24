//! Embedded font programs, read with ttf-parser: metrics and Unicode recovery when a font has
//! no ToUnicode map (TrueType `cmap`, CFF charset names, `post` names, Type 1 encodings).

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use hayro_syntax::object::{Name, Stream};
use ttf_parser::{cff, Face, GlyphId, PlatformId};

/// The flavour of an embedded program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// `FontFile2` or OpenType with `glyf`.
    TrueType,
    /// Bare CFF (`Type1C`, `CIDFontType0C`).
    Cff,
    /// OpenType wrapper (`FontFile3 /OpenType`).
    OpenType,
    /// Type 1 (`FontFile`).
    Type1,
}

/// A decoded embedded program.
pub(super) struct Program<'a> {
    pub kind: Kind,
    pub data: Vec<u8>,
    _p: core::marker::PhantomData<&'a ()>,
}

impl<'a> Program<'a> {
    fn new(kind: Kind, s: Stream<'_>) -> Option<Self> {
        let data = s.decoded().ok()?.into_owned();
        Some(Self {
            kind,
            data,
            _p: core::marker::PhantomData,
        })
    }

    pub fn truetype(s: Stream<'_>) -> Option<Self> {
        Self::new(Kind::TrueType, s)
    }

    pub fn type1(s: Stream<'_>) -> Option<Self> {
        Self::new(Kind::Type1, s)
    }

    pub fn font_file3(s: Stream<'_>) -> Option<Self> {
        let kind = match s.dict().get::<Name<'_>>(b"Subtype").as_deref() {
            Some(b"OpenType") => Kind::OpenType,
            _ => Kind::Cff,
        };
        Self::new(kind, s)
    }

    fn face(&self) -> Option<Face<'_>> {
        match self.kind {
            Kind::TrueType | Kind::OpenType => Face::parse(&self.data, 0).ok(),
            _ => None,
        }
    }

    fn cff(&self) -> Option<cff::Table<'_>> {
        match self.kind {
            Kind::Cff => cff::Table::parse(&self.data),
            _ => None,
        }
    }

    /// hhea ascender/descender ÷ unitsPerEm for sfnt programs.
    pub fn ascent_descent(&self) -> Option<(f32, f32)> {
        let f = self.face()?;
        let hhea = f.tables().hhea;
        let upem = f.units_per_em() as f32;
        if upem <= 0.0 || hhea.ascender <= hhea.descender {
            return None;
        }
        Some((hhea.ascender as f32 / upem, hhea.descender as f32 / upem))
    }

    /// The program's own code → glyph-name encoding (Type 1 `/Encoding`, CFF encoding).
    pub fn code_names(&self) -> Option<Vec<(u8, String)>> {
        match self.kind {
            Kind::Type1 => type1_encoding(&self.data),
            Kind::Cff => {
                let t = self.cff()?;
                let mut v = Vec::new();
                for code in 0..=255u8 {
                    if let Some(n) = t.glyph_index(code).and_then(|g| t.glyph_name(g)) {
                        if n != ".notdef" {
                            v.push((code, String::from(n)));
                        }
                    }
                }
                Some(v)
            }
            _ => None,
        }
    }

    /// Glyph id → Unicode from the sfnt's Unicode cmaps, else `post`/CFF glyph names.
    pub fn gid_to_unicode(&self) -> BTreeMap<u16, char> {
        let mut m = BTreeMap::new();
        if let Some(face) = self.face() {
            if let Some(cmap) = face.tables().cmap {
                for st in cmap.subtables {
                    if !st.is_unicode() {
                        continue;
                    }
                    st.codepoints(|cp| {
                        if let (Some(g), Some(c)) = (st.glyph_index(cp), char::from_u32(cp)) {
                            m.entry(g.0).or_insert(c);
                        }
                    });
                }
            }
            if m.is_empty() {
                let mut s = String::new();
                for g in 0..face.number_of_glyphs() {
                    s.clear();
                    if let Some(n) = face.glyph_name(GlyphId(g)) {
                        if super::agl::glyph_name_to_unicode(n, false, &mut s) {
                            if let Some(c) = s.chars().next() {
                                m.insert(g, c);
                            }
                        }
                    }
                }
            }
        }
        m
    }

    /// Simple TrueType: code → glyph id through the (3,0) / (1,0) / (3,1) subtables.
    pub fn tt_code_to_gid(&self, code: u8) -> Option<u16> {
        let face = self.face()?;
        let cmap = face.tables().cmap?;
        for st in cmap.subtables {
            let g = match (st.platform_id, st.encoding_id) {
                (PlatformId::Windows, 0) => st
                    .glyph_index(0xF000 + code as u32)
                    .or_else(|| st.glyph_index(code as u32)),
                (PlatformId::Macintosh, 0) => st.glyph_index(code as u32),
                _ => None,
            };
            if let Some(g) = g.filter(|g| g.0 != 0) {
                return Some(g.0);
            }
        }
        None
    }
}

/// `dup <code> /<name> put` entries of a Type 1 program's cleartext `/Encoding`; `None` for
/// `StandardEncoding`.
fn type1_encoding(data: &[u8]) -> Option<Vec<(u8, String)>> {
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
