//! Embedded encoding CMaps (code → CID), ISO 32000-1 §9.7.5.

use alloc::string::String;
use alloc::vec::Vec;

use super::{be, bytes_of};
use crate::content::{Lexer, Operand};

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
