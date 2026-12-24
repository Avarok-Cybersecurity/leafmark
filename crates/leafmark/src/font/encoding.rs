//! Base encodings of simple fonts as glyph-name tables (ISO 32000-1 Annex D), and
//! PDFDocEncoding for text strings.

use super::std14;

/// A base encoding named in a font's `/Encoding` or implied by the font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseEncoding {
    /// Adobe StandardEncoding.
    Standard,
    /// WinAnsiEncoding (Windows-1252 per Annex D).
    WinAnsi,
    /// MacRomanEncoding.
    MacRoman,
    /// MacExpertEncoding (not tabulated yet: treated as having no names).
    MacExpert,
    /// Symbol's built-in encoding.
    Symbol,
    /// ZapfDingbats' built-in encoding.
    ZapfDingbats,
}

impl BaseEncoding {
    /// From an `/Encoding` or `/BaseEncoding` name.
    pub fn from_name(n: &[u8]) -> Option<Self> {
        Some(match n {
            b"StandardEncoding" => Self::Standard,
            b"WinAnsiEncoding" => Self::WinAnsi,
            b"MacRomanEncoding" => Self::MacRoman,
            b"MacExpertEncoding" => Self::MacExpert,
            _ => return None,
        })
    }

    /// The glyph name for `code`, `""` when unassigned.
    pub fn name(self, code: u8) -> &'static str {
        let c = code as usize;
        match self {
            Self::Standard => std14::builtin_encoding(std14::TIMES_ROMAN)[c],
            Self::Symbol => std14::builtin_encoding(std14::SYMBOL)[c],
            Self::ZapfDingbats => std14::builtin_encoding(std14::ZAPF)[c],
            Self::WinAnsi => win_ansi(code),
            Self::MacRoman => mac_roman(code),
            Self::MacExpert => "",
        }
    }
}

#[rustfmt::skip]
const ASCII: [&str; 95] = [
    "space", "exclam", "quotedbl", "numbersign", "dollar", "percent", "ampersand", "quotesingle",
    "parenleft", "parenright", "asterisk", "plus", "comma", "hyphen", "period", "slash", "zero",
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "colon", "semicolon",
    "less", "equal", "greater", "question", "at", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J",
    "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "bracketleft",
    "backslash", "bracketright", "asciicircum", "underscore", "grave", "a", "b", "c", "d", "e",
    "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x",
    "y", "z", "braceleft", "bar", "braceright", "asciitilde",
];

/// Latin-1 0xA0..=0xFF.
#[rustfmt::skip]
const LATIN1_HIGH: [&str; 96] = [
    "space", "exclamdown", "cent", "sterling", "currency", "yen", "brokenbar", "section",
    "dieresis", "copyright", "ordfeminine", "guillemotleft", "logicalnot", "hyphen", "registered",
    "macron", "degree", "plusminus", "twosuperior", "threesuperior", "acute", "mu", "paragraph",
    "periodcentered", "cedilla", "onesuperior", "ordmasculine", "guillemotright", "onequarter",
    "onehalf", "threequarters", "questiondown", "Agrave", "Aacute", "Acircumflex", "Atilde",
    "Adieresis", "Aring", "AE", "Ccedilla", "Egrave", "Eacute", "Ecircumflex", "Edieresis",
    "Igrave", "Iacute", "Icircumflex", "Idieresis", "Eth", "Ntilde", "Ograve", "Oacute",
    "Ocircumflex", "Otilde", "Odieresis", "multiply", "Oslash", "Ugrave", "Uacute", "Ucircumflex",
    "Udieresis", "Yacute", "Thorn", "germandbls", "agrave", "aacute", "acircumflex", "atilde",
    "adieresis", "aring", "ae", "ccedilla", "egrave", "eacute", "ecircumflex", "edieresis",
    "igrave", "iacute", "icircumflex", "idieresis", "eth", "ntilde", "ograve", "oacute",
    "ocircumflex", "otilde", "odieresis", "divide", "oslash", "ugrave", "uacute", "ucircumflex",
    "udieresis", "yacute", "thorn", "ydieresis",
];

#[rustfmt::skip]
const WIN_80: [&str; 32] = [
    "Euro", "bullet", "quotesinglbase", "florin", "quotedblbase", "ellipsis", "dagger",
    "daggerdbl", "circumflex", "perthousand", "Scaron", "guilsinglleft", "OE", "bullet", "Zcaron",
    "bullet", "bullet", "quoteleft", "quoteright", "quotedblleft", "quotedblright", "bullet",
    "endash", "emdash", "tilde", "trademark", "scaron", "guilsinglright", "oe", "bullet", "zcaron",
    "Ydieresis",
];

fn win_ansi(code: u8) -> &'static str {
    match code {
        0x20..=0x7E => ASCII[(code - 0x20) as usize],
        0x7F => "bullet",
        0x80..=0x9F => WIN_80[(code - 0x80) as usize],
        0xA0..=0xFF => LATIN1_HIGH[(code - 0xA0) as usize],
        _ => "",
    }
}

#[rustfmt::skip]
const MAC_80: [&str; 128] = [
    "Adieresis", "Aring", "Ccedilla", "Eacute", "Ntilde", "Odieresis", "Udieresis", "aacute",
    "agrave", "acircumflex", "adieresis", "atilde", "aring", "ccedilla", "eacute", "egrave",
    "ecircumflex", "edieresis", "iacute", "igrave", "icircumflex", "idieresis", "ntilde", "oacute",
    "ograve", "ocircumflex", "odieresis", "otilde", "uacute", "ugrave", "ucircumflex", "udieresis",
    "dagger", "degree", "cent", "sterling", "section", "bullet", "paragraph", "germandbls",
    "registered", "copyright", "trademark", "acute", "dieresis", "notequal", "AE", "Oslash",
    "infinity", "plusminus", "lessequal", "greaterequal", "yen", "mu", "partialdiff", "summation",
    "product", "pi", "integral", "ordfeminine", "ordmasculine", "Omega", "ae", "oslash",
    "questiondown", "exclamdown", "logicalnot", "radical", "florin", "approxequal", "Delta",
    "guillemotleft", "guillemotright", "ellipsis", "space", "Agrave", "Atilde", "Otilde", "OE",
    "oe", "endash", "emdash", "quotedblleft", "quotedblright", "quoteleft", "quoteright", "divide",
    "lozenge", "ydieresis", "Ydieresis", "fraction", "currency", "guilsinglleft", "guilsinglright",
    "fi", "fl", "daggerdbl", "periodcentered", "quotesinglbase", "quotedblbase", "perthousand",
    "Acircumflex", "Ecircumflex", "Aacute", "Edieresis", "Egrave", "Iacute", "Icircumflex",
    "Idieresis", "Igrave", "Oacute", "Ocircumflex", "apple", "Ograve", "Uacute", "Ucircumflex",
    "Ugrave", "dotlessi", "circumflex", "tilde", "macron", "breve", "dotaccent", "ring", "cedilla",
    "hungarumlaut", "ogonek", "caron",
];

fn mac_roman(code: u8) -> &'static str {
    match code {
        0x20..=0x7E => ASCII[(code - 0x20) as usize],
        0x80..=0xFF => MAC_80[(code - 0x80) as usize],
        _ => "",
    }
}

#[rustfmt::skip]
const PDFDOC_18: [char; 8] = ['˘', 'ˇ', 'ˆ', '˙', '˝', '˛', '˚', '˜'];
#[rustfmt::skip]
const PDFDOC_80: [char; 33] = [
    '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚', '™',
    'ﬁ', 'ﬂ', 'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž', '\u{FFFD}', '€',
];

/// Decode one PDFDocEncoding byte.
pub fn pdfdoc_char(b: u8) -> char {
    match b {
        0x18..=0x1F => PDFDOC_18[(b - 0x18) as usize],
        0x80..=0xA0 => PDFDOC_80[(b - 0x80) as usize],
        _ => b as char,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables() {
        assert_eq!(BaseEncoding::Standard.name(0x27), "quoteright");
        assert_eq!(BaseEncoding::Standard.name(0xA4), "fraction");
        assert_eq!(BaseEncoding::WinAnsi.name(0x80), "Euro");
        assert_eq!(BaseEncoding::WinAnsi.name(0xE9), "eacute");
        assert_eq!(BaseEncoding::WinAnsi.name(0x09), "");
        assert_eq!(BaseEncoding::MacRoman.name(0x8E), "eacute");
        assert_eq!(BaseEncoding::MacRoman.name(0xD2), "quotedblleft");
        assert_eq!(BaseEncoding::MacRoman.name(0xFF), "caron");
        assert_eq!(BaseEncoding::Symbol.name(b'a'), "alpha");
        assert_eq!(pdfdoc_char(0x93), 'ﬁ');
        assert_eq!(pdfdoc_char(0xA0), '€');
        assert_eq!(pdfdoc_char(0xE9), 'é');
    }
}
