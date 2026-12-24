//! In-place number parsing for content streams (§7.3.3).

/// Parses a PDF number (no exponent). `None` when `tok` is not one.
pub fn parse_number(tok: &[u8]) -> Option<f32> {
    let (neg, rest) = match tok.first()? {
        b'-' => (true, &tok[1..]),
        b'+' => (false, &tok[1..]),
        _ => (false, tok),
    };
    let mut int: u64 = 0;
    let mut i = 0;
    let mut digits = 0;
    while i < rest.len() && rest[i].is_ascii_digit() {
        int = int
            .saturating_mul(10)
            .saturating_add((rest[i] - b'0') as u64);
        i += 1;
        digits += 1;
    }
    let mut v = int as f64;
    if i < rest.len() && rest[i] == b'.' {
        i += 1;
        let mut scale = 0.1f64;
        while i < rest.len() && rest[i].is_ascii_digit() {
            v += (rest[i] - b'0') as f64 * scale;
            scale *= 0.1;
            i += 1;
            digits += 1;
        }
    }
    // Trailing junk like `1.2.3` or `--5`: take the numeric prefix, as viewers do.
    if digits == 0 {
        return None;
    }
    Some(if neg { -v as f32 } else { v as f32 })
}
