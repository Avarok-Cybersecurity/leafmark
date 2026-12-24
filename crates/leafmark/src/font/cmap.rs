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

/// Code → CID, from an embedded (or Identity) encoding CMap.
#[derive(Debug, Clone, Default)]
pub struct EncodingCMap {
    /// (byte length, low, high) code-space ranges.
    pub codespace: Vec<(u8, u32, u32)>,
    /// Sorted (low, high, first CID) ranges; single codes have low == high.
    pub cids: Vec<(u32, u32, u32)>,
    /// 1 for vertical.
    pub wmode: u8,
    /// Name given to `usecmap` (e.g. `Identity-H`), resolved by the caller.
    pub usecmap: Option<String>,
}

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
                    t.clear();
                    utf16be(&b, &mut t);
                    // Empty and NUL targets map nothing: the encoding's value stands (measured).
                    if !t.is_empty() && t != "\0" {
                        let u = out.pool.intern(&t);
                        out.entries.push((be(&a), u));
                    }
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
                        t.clear();
                        utf16be(b, t);
                        let u = out.pool.intern(t);
                        out.entries.push((code, u));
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
                    t.clear();
                    utf16be(b, t);
                    let u = out.pool.intern(t);
                    out.entries.push((lo + k, u));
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

/// Parses an embedded encoding CMap.
pub fn parse_encoding(data: &[u8]) -> EncodingCMap {
    let mut out = EncodingCMap::default();
    let mut lx = Lexer::new(data);
    let mut ops = Vec::new();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let mut last_name: Option<String> = None;
    while let Some(kw) = lx.next_op(&mut ops) {
        match kw {
            b"endcodespacerange" => {
                for p in ops.chunks(2) {
                    if p.len() == 2 && bytes_of(&p[0], &mut a) && bytes_of(&p[1], &mut b) {
                        out.codespace
                            .push((a.len().clamp(1, 4) as u8, be(&a), be(&b)));
                    }
                }
            }
            b"endcidrange" => {
                for p in ops.chunks(3) {
                    if let [x, y, Operand::Num(c)] = p {
                        if bytes_of(x, &mut a) && bytes_of(y, &mut b) {
                            out.cids.push((be(&a), be(&b), *c as u32));
                        }
                    }
                }
            }
            b"endcidchar" => {
                for p in ops.chunks(2) {
                    if let [x, Operand::Num(c)] = p {
                        if bytes_of(x, &mut a) {
                            out.cids.push((be(&a), be(&a), *c as u32));
                        }
                    }
                }
            }
            b"def" => {
                if let [Operand::Name(b"WMode"), Operand::Num(v)] = ops.as_slice() {
                    out.wmode = (*v as u8).min(1);
                }
            }
            b"usecmap" => out.usecmap = last_name.take(),
            _ => {}
        }
        if let Some(Operand::Name(n)) = ops.last() {
            last_name = core::str::from_utf8(n).ok().map(String::from);
        }
    }
    out.cids.sort_by_key(|r| r.0);
    out
}

impl EncodingCMap {
    /// Identity-H / Identity-V.
    pub fn identity(wmode: u8) -> Self {
        Self {
            codespace: alloc::vec![(2, 0, 0xFFFF)],
            cids: Vec::new(),
            wmode,
            usecmap: None,
        }
    }

    /// Splits the next code from `bytes`: (code, bytes used). Falls back to one byte; empty
    /// input uses nothing.
    pub fn next_code(&self, bytes: &[u8]) -> (u32, usize) {
        if bytes.is_empty() {
            return (0, 0);
        }
        for n in 1..=4usize {
            if n > bytes.len() {
                break;
            }
            let c = be(&bytes[..n]);
            if self
                .codespace
                .iter()
                .any(|&(len, lo, hi)| len as usize == n && c >= lo && c <= hi)
            {
                return (c, n);
            }
        }
        let n = self
            .codespace
            .first()
            .map_or(1, |c| c.0 as usize)
            .min(bytes.len())
            .max(1);
        (be(&bytes[..n]), n)
    }

    /// The CID of `code`; identity when the map has no ranges.
    pub fn cid(&self, code: u32) -> Option<u32> {
        if self.cids.is_empty() {
            return Some(code);
        }
        let i = self.cids.partition_point(|r| r.0 <= code);
        let r = self.cids.get(i.checked_sub(1)?)?;
        (code <= r.1).then(|| r.2 + (code - r.0))
    }
}
