//! Embedded font programs, read with read-fonts: metrics and Unicode recovery when a font has
//! no ToUnicode map (TrueType `cmap`, CFF charset names, `post` names, Type 1 encodings).

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use hayro_syntax::object::{Name, Stream};
use read_fonts::ps::cff::CffFontRef;
use read_fonts::ps::{PredefinedEncoding, Sid};
use read_fonts::tables::cmap::PlatformId;
use read_fonts::types::{GlyphId, Tag};
use read_fonts::{FontRef, TableProvider};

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

    /// The sfnt, when it has the tables every font needs (`head`, `hhea`, `maxp`).
    fn face(&self) -> Option<FontRef<'_>> {
        match self.kind {
            Kind::TrueType | Kind::OpenType => {
                let f = FontRef::new(&self.data).ok()?;
                let required = [b"head", b"hhea", b"maxp"];
                required
                    .iter()
                    .all(|t| f.table_data(Tag::new(t)).is_some())
                    .then_some(f)
            }
            _ => None,
        }
    }

    fn cff(&self) -> Option<CffFontRef<'_>> {
        match self.kind {
            Kind::Cff => CffFontRef::new_cff(&self.data, 0, None).ok(),
            _ => None,
        }
    }

    /// hhea ascender/descender ÷ unitsPerEm for sfnt programs.
    pub fn ascent_descent(&self) -> Option<(f32, f32)> {
        let f = self.face()?;
        let hhea = f.hhea().ok()?;
        let (asc, desc) = (hhea.ascender().to_i16(), hhea.descender().to_i16());
        let upem = f.head().ok()?.units_per_em() as f32;
        if upem <= 0.0 || asc <= desc {
            return None;
        }
        Some((asc as f32 / upem, desc as f32 / upem))
    }

    /// Whether an sfnt reads as serif: by its OS/2 family class (1–7 are the serif classes)
    /// when it has an OS/2 table, else true (measured).
    pub fn sfnt_is_serif(&self) -> bool {
        let Some(f) = self.face() else { return true };
        let os2 = f.table_data(Tag::new(b"OS/2"));
        match os2.as_ref().and_then(|t| t.as_bytes().get(30)) {
            Some(&class) => (1..=7).contains(&class),
            None => true,
        }
    }

    /// The program's own code → glyph-name encoding (Type 1 `/Encoding`, CFF encoding).
    pub fn code_names(&self) -> Option<Vec<(u8, String)>> {
        match self.kind {
            Kind::Type1 => type1_encoding(&self.data),
            Kind::Cff => {
                let t = self.cff()?;
                let mut v = Vec::new();
                for code in 0..=255u8 {
                    if let Some(n) = cff_code_gid(&t, code).and_then(|g| cff_glyph_name(&t, g)) {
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
        let Some(face) = self.face() else { return m };
        if let Ok(cmap) = face.cmap() {
            for r in cmap.encoding_records() {
                let Ok(st) = r.subtable(cmap.offset_data()) else {
                    continue;
                };
                if !is_unicode(r.platform_id(), r.encoding_id(), st.format()) {
                    continue;
                }
                for (cp, g) in st.iter() {
                    if let (Ok(g), Some(c)) = (u16::try_from(g.to_u32()), char::from_u32(cp)) {
                        m.entry(g).or_insert(c);
                    }
                }
            }
        }
        if m.is_empty() {
            let post: BTreeMap<u32, &str> = face
                .post()
                .map(|p| p.glyph_names().map(|(g, n)| (g.to_u32(), n)).collect())
                .unwrap_or_default();
            let cff = face
                .table_data(Tag::new(b"CFF "))
                .and_then(|d| CffFontRef::new_cff(d.as_bytes(), 0, None).ok());
            let glyphs = face.maxp().map_or(0, |m| m.num_glyphs());
            let mut s = String::new();
            for g in 0..glyphs {
                let name = post.get(&(g as u32)).copied().or_else(|| {
                    cff.as_ref()
                        .and_then(|t| cff_glyph_name(t, GlyphId::new(g as u32)))
                });
                s.clear();
                if let Some(n) = name {
                    if super::agl::glyph_name_to_unicode(n, false, &mut s) {
                        if let Some(c) = s.chars().next() {
                            m.insert(g, c);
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
        let cmap = face.cmap().ok()?;
        for r in cmap.encoding_records() {
            let Ok(st) = r.subtable(cmap.offset_data()) else {
                continue;
            };
            let g = match (r.platform_id(), r.encoding_id()) {
                (PlatformId::Windows, 0) => st
                    .map_codepoint(0xF000 + code as u32)
                    .or_else(|| st.map_codepoint(code as u32)),
                (PlatformId::Macintosh, 0) => st.map_codepoint(code as u32),
                _ => None,
            };
            if let Some(g) = g.and_then(|g| u16::try_from(g.to_u32()).ok()) {
                if g != 0 {
                    return Some(g);
                }
            }
        }
        None
    }
}

/// Unicode cmaps: platform Unicode, Windows BMP (3,1), Windows full repertoire (3,10) in
/// format 12 or 13.
fn is_unicode(platform: PlatformId, encoding: u16, format: u16) -> bool {
    match platform {
        PlatformId::Unicode => true,
        PlatformId::Windows => encoding == 1 || (encoding == 10 && matches!(format, 12 | 13)),
        _ => false,
    }
}

/// A bare CFF code's glyph: the font's encoding, else the Standard encoding (custom
/// encodings need not list every glyph). CID-keyed fonts have none.
fn cff_code_gid(t: &CffFontRef<'_>, code: u8) -> Option<GlyphId> {
    if t.is_cid() {
        return None;
    }
    t.encoding().and_then(|e| e.map(code)).or_else(|| {
        let sid = PredefinedEncoding::Standard.sid(code)?;
        t.charset()?.glyph_id(sid)
    })
}

/// A CFF glyph's charset name; CID-keyed fonts have none.
fn cff_glyph_name<'a>(t: &CffFontRef<'a>, g: GlyphId) -> Option<&'a str> {
    if t.is_cid() {
        return None;
    }
    let sid: Sid = t.charset()?.string_id(g)?;
    core::str::from_utf8(t.string(sid)?).ok()
}

/// FontInfo facts of a Type 1 program's cleartext part.
#[derive(Debug, Clone, Default)]
pub(super) struct Type1Info {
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
