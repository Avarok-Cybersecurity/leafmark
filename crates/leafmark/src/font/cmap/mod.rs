//! CMap parsing (Adobe TN #5014, ISO 32000-1 §9.7.5, §9.10.3): ToUnicode maps and embedded
//! encoding CMaps. Reuses the content lexer: CMap files share the token syntax.

use alloc::string::String;
use alloc::vec::Vec;

use super::uni::{utf16be, Uni, UniPool};
use crate::content::{decode_hex, decode_literal, Lexer, Operand};

/// Code → Unicode, as given by a ToUnicode CMap.
#[derive(Debug, Clone, Default)]
pub struct ToUnicode {
    /// Sorted, non-overlapping single-code entries.
    pub entries: Vec<(u32, Uni)>,
    /// Pool for multi-scalar targets.
    pub pool: UniPool,
}

impl ToUnicode {
    /// The mapping for `code`.
    pub fn get(&self, code: u32) -> Uni {
        match self.entries.binary_search_by_key(&code, |e| e.0) {
            Ok(i) => self.entries[i].1,
            Err(_) => Uni::None,
        }
    }
}

mod encoding;

pub use encoding::{parse_encoding, EncodingCMap};

fn bytes_of(op: &Operand<'_>, buf: &mut Vec<u8>) -> bool {
    buf.clear();
    match op {
        Operand::Hex(h) => decode_hex(h, buf),
        Operand::Str(s) => decode_literal(s, buf),
        _ => return false,
    }
    true
}

fn be(b: &[u8]) -> u32 {
    b.iter().take(4).fold(0u32, |a, &x| a << 8 | x as u32)
}

/// Parses a ToUnicode CMap. Malformed entries are skipped; the count is returned.
pub fn parse_to_unicode(data: &[u8]) -> (ToUnicode, usize) {
    let mut out = ToUnicode::default();
    let mut bad = 0usize;
    let mut lx = Lexer::new(data);
    let mut ops = Vec::new();
    let (mut a, mut b, mut t) = (Vec::new(), Vec::new(), String::new());
    while let Some(kw) = lx.next_op(&mut ops) {
        match kw {
            b"endbfchar" => {
                for pair in ops.chunks(2) {
                    if pair.len() != 2 || !bytes_of(&pair[0], &mut a) || !bytes_of(&pair[1], &mut b)
                    {
                        bad += 1;
                        continue;
                    }
                    push_target(&mut out, be(&a), &b, &mut t);
                }
            }
            b"endbfrange" => bad += bfrange(&ops, &mut out, &mut a, &mut b, &mut t),
            _ => {}
        }
    }
    out.entries.sort_by_key(|e| e.0);
    // Later definitions win (dedup keeps the first of equal keys, so reverse-stable).
    out.entries.reverse();
    out.entries.dedup_by_key(|e| e.0);
    out.entries.reverse();
    (out, bad)
}

/// Records one target (measured): empty targets and lone control characters map nothing, so
/// the encoding's value stands; a lone tab, line feed or carriage return becomes a space.
fn push_target(out: &mut ToUnicode, code: u32, utf16: &[u8], t: &mut String) {
    t.clear();
    utf16be(utf16, t);
    let mut cs = t.chars();
    if let (Some(c), None) = (cs.next(), cs.next()) {
        match c {
            '\t' | '\n' | '\r' => *t = String::from(' '),
            c if c.is_control() => return,
            _ => {}
        }
    }
    if !t.is_empty() {
        let u = out.pool.intern(t);
        out.entries.push((code, u));
    }
}

fn bfrange(
    ops: &[Operand<'_>],
    out: &mut ToUnicode,
    a: &mut Vec<u8>,
    b: &mut Vec<u8>,
    t: &mut String,
) -> usize {
    let mut bad = 0;
    let mut i = 0;
    let mut hi_buf = Vec::new();
    while i + 2 < ops.len() {
        if !bytes_of(&ops[i], a) || !bytes_of(&ops[i + 1], &mut hi_buf) {
            bad += 1;
            i += 1;
            continue;
        }
        let (lo, hi) = (be(a), be(&hi_buf));
        if hi < lo || hi - lo > 0xFFFF {
            bad += 1;
            i += 3;
            continue;
        }
        match ops.get(i + 2) {
            Some(Operand::ArrBegin) => {
                let mut j = i + 3;
                let mut code = lo;
                while j < ops.len() && ops[j] != Operand::ArrEnd {
                    if bytes_of(&ops[j], b) && code <= hi {
                        push_target(out, code, b, t);
                    }
                    code += 1;
                    j += 1;
                }
                i = j + 1;
            }
            Some(op) if bytes_of(op, b) && b.len() >= 2 => {
                let n = b.len();
                let last = u16::from_be_bytes([b[n - 2], b[n - 1]]);
                for k in 0..=(hi - lo) {
                    let v = last as u32 + k;
                    if v > 0xFFFF {
                        break;
                    }
                    b[n - 2..].copy_from_slice(&(v as u16).to_be_bytes());
                    push_target(out, lo + k, b, t);
                }
                i += 3;
            }
            _ => {
                bad += 1;
                i += 3;
            }
        }
    }
    bad
}
