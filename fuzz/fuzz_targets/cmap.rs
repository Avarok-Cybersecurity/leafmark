//! Parses arbitrary bytes as a ToUnicode CMap and as an encoding CMap, then looks codes up:
//! must never panic.
#![no_main]

use leafmark::font::cmap::{parse_encoding, parse_to_unicode};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let (tu, _) = parse_to_unicode(data);
    for &(code, _) in tu.entries.iter().take(64) {
        let _ = tu.get(code);
        let _ = tu.get(code.wrapping_add(1));
    }
    let enc = parse_encoding(data);
    let mut rest = data;
    while !rest.is_empty() {
        let (code, n) = enc.next_code(rest);
        let _ = enc.cid(code);
        let _ = tu.get(code);
        rest = &rest[n.clamp(1, rest.len())..];
    }
});
