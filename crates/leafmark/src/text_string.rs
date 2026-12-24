//! PDF text strings (ISO 32000-1 §7.9.2.2): PDFDocEncoding, UTF-16BE with BOM, or UTF-8 with BOM.

use alloc::string::String;

use crate::font::encoding::pdfdoc_char;
use crate::font::uni::utf16be;

/// Decodes a text string's bytes.
pub fn decode_text_string(b: &[u8]) -> String {
    let mut s = String::new();
    if let Some(rest) = b.strip_prefix(&[0xFE, 0xFF]) {
        utf16be(rest, &mut s);
    } else if let Some(rest) = b.strip_prefix(&[0xFF, 0xFE]) {
        let units = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c));
        s.extend(char::decode_utf16(units).map(|r| r.unwrap_or('\u{FFFD}')));
    } else if let Some(rest) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        s.push_str(&String::from_utf8_lossy(rest));
    } else {
        s.extend(b.iter().map(|&c| pdfdoc_char(c)));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes() {
        assert_eq!(decode_text_string(b"T\xe9st"), "Tést");
        assert_eq!(decode_text_string(&[0xFE, 0xFF, 0, 0xC4, 0, 0x42]), "ÄB");
        assert_eq!(decode_text_string(b"\xef\xbb\xbfh\xc3\xa9"), "hé");
    }
}
