//! Lexes arbitrary content-stream bytes and decodes every string operand: must never panic.
#![no_main]

use leafmark::content::{decode_hex, decode_literal, Lexer, Operand};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut lx = Lexer::new(data);
    let mut ops = Vec::new();
    let mut buf = Vec::new();
    while lx.next_op(&mut ops).is_some() {
        for op in &ops {
            buf.clear();
            match op {
                Operand::Str(s) => decode_literal(s, &mut buf),
                Operand::Hex(h) => decode_hex(h, &mut buf),
                _ => {}
            }
        }
    }
});
