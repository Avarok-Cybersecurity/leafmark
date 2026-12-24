//! Compact Unicode values for character codes: one scalar inline, longer strings in a per-font
//! pool, so tables stay flat and nothing is allocated per glyph.

use alloc::string::String;

/// U+FFFD, which a ToUnicode entry uses to say "unknown".
pub const REPLACEMENT: char = '\u{FFFD}';

/// The Unicode text of one character code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Uni {
    /// No mapping known.
    #[default]
    None,
    /// One scalar.
    Char(char),
    /// Several scalars: byte range in the font's [`UniPool`].
    Pool(u32, u32),
}

/// Backing store for multi-scalar values.
#[derive(Debug, Clone, Default)]
pub struct UniPool(String);

impl UniPool {
    /// Interns `s`.
    pub fn intern(&mut self, s: &str) -> Uni {
        let mut it = s.chars();
        match (it.next(), it.next()) {
            (None, _) => Uni::None,
            (Some(c), None) => Uni::Char(c),
            _ => {
                let start = self.0.len() as u32;
                self.0.push_str(s);
                Uni::Pool(start, self.0.len() as u32)
            }
        }
    }

    /// The text of a pooled value (empty for others).
    pub fn get(&self, u: Uni) -> &str {
        match u {
            Uni::Pool(a, b) => self.0.get(a as usize..b as usize).unwrap_or(""),
            _ => "",
        }
    }
}

/// Decodes UTF-16BE (unpaired surrogates become U+FFFD), appending to `out`.
pub fn utf16be(bytes: &[u8], out: &mut String) {
    let units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_be_bytes(*c));
    for r in char::decode_utf16(units) {
        out.push(r.unwrap_or('\u{FFFD}'));
    }
}
