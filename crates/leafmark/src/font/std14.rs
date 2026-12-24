//! Standard 14 font metrics compiled from Adobe's Core14 AFM files (`data/afm/`, licence in
//! `data/afm/MustRead.html`), plus the ascender/descender PyMuPDF reports (spec 03 §6.5).

/// One font's AFM data.
pub(super) struct Std14Data {
    pub name: &'static str,
    pub bbox: [i32; 4],
    /// (glyph name, width), sorted by name.
    pub widths: &'static [(&'static str, u16)],
    pub encoding: [&'static str; 256],
}

include!(concat!(env!("OUT_DIR"), "/afm_table.rs"));

/// Index of Symbol in the table.
pub const SYMBOL: usize = 8;
/// Index of Times-Roman (its built-in encoding is StandardEncoding).
pub const TIMES_ROMAN: usize = 12;
/// Index of ZapfDingbats.
pub const ZAPF: usize = 13;

/// (ascender, descender) in em, in table order (spec 03 §6.5).
const ASC_DESC: [(f32, f32); 14] = [
    (0.932, -0.317),
    (1.007, -0.393),
    (0.997, -0.393),
    (0.920, -0.317),
    (1.075, -0.299),
    (1.070, -0.307),
    (1.073, -0.309),
    (1.070, -0.284),
    (1.010, -0.293),
    (1.044, -0.341),
    (0.972, -0.324),
    (0.951, -0.270),
    (1.053, -0.281),
    (0.819, -0.144),
];

/// The standard-14 index for a base font name, accepting the common aliases (Arial, TimesNewRoman,
/// CourierNew with `,Bold` style suffixes).
pub fn lookup(base: &str) -> Option<usize> {
    if let Ok(i) = FONTS.binary_search_by(|f| f.name.cmp(base)) {
        return Some(i);
    }
    let (family, style) = match base.split_once([',', '-']) {
        Some((f, s)) => (f, s),
        None => (base, ""),
    };
    let fam = match family {
        "Arial" | "ArialMT" | "Helvetica" => "Helvetica",
        "TimesNewRoman" | "TimesNewRomanPS" | "TimesNewRomanPSMT" | "Times" => "Times",
        "CourierNew" | "CourierNewPSMT" | "Courier" => "Courier",
        "Symbol" => return Some(SYMBOL),
        "ZapfDingbats" => return Some(ZAPF),
        _ => return None,
    };
    let s = style.to_ascii_lowercase();
    let bold = s.contains("bold");
    let italic = s.contains("italic") || s.contains("oblique");
    let name = match (fam, bold, italic) {
        ("Times", false, false) => "Times-Roman",
        ("Times", true, false) => "Times-Bold",
        ("Times", false, true) => "Times-Italic",
        ("Times", true, true) => "Times-BoldItalic",
        ("Helvetica", false, false) => "Helvetica",
        ("Helvetica", true, false) => "Helvetica-Bold",
        ("Helvetica", false, true) => "Helvetica-Oblique",
        ("Helvetica", true, true) => "Helvetica-BoldOblique",
        (_, false, false) => "Courier",
        (_, true, false) => "Courier-Bold",
        (_, false, true) => "Courier-Oblique",
        (_, true, true) => "Courier-BoldOblique",
    };
    FONTS.binary_search_by(|f| f.name.cmp(name)).ok()
}

/// The font's canonical name.
pub fn name(i: usize) -> &'static str {
    FONTS[i].name
}

/// Width of `glyph` in 1/1000 em, if the font has it.
pub fn width(i: usize, glyph: &str) -> Option<u16> {
    let w = FONTS[i].widths;
    w.binary_search_by(|(n, _)| (*n).cmp(glyph))
        .ok()
        .map(|k| w[k].1)
}

/// The font's built-in encoding.
pub fn builtin_encoding(i: usize) -> &'static [&'static str; 256] {
    &FONTS[i].encoding
}

/// (ascender, descender) in em as PyMuPDF reports them.
pub fn ascender_descender(i: usize) -> (f32, f32) {
    ASC_DESC[i]
}

/// FontBBox in glyph units.
pub fn bbox(i: usize) -> [i32; 4] {
    FONTS[i].bbox
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics() {
        let h = lookup("Helvetica").unwrap();
        assert_eq!(width(h, "A"), Some(667));
        assert_eq!(ascender_descender(h), (1.075, -0.299));
        assert_eq!(
            lookup("Arial,BoldItalic").map(name),
            Some("Helvetica-BoldOblique")
        );
        assert_eq!(
            lookup("TimesNewRomanPS-BoldMT").map(name),
            Some("Times-Bold")
        );
        assert_eq!(builtin_encoding(SYMBOL)[b'a' as usize], "alpha");
        assert_eq!(name(TIMES_ROMAN), "Times-Roman");
        assert_eq!(name(ZAPF), "ZapfDingbats");
        assert!(lookup("Garamond").is_none());
    }
}
