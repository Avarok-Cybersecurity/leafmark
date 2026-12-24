//! Type 3 metrics: FontBBox through FontMatrix, or the union of the glyph procedures' `d1`
//! boxes when the FontBBox is empty (measured behaviour).

use alloc::vec::Vec;

use hayro_syntax::object::{Dict, Rect, Stream};

use crate::content::{Lexer, Operand};

/// (ascender, descender) in em of the text space.
pub(super) fn metrics(dict: &Dict<'_>, fm: &[f32; 6]) -> (f32, f32) {
    let scale = fm[3];
    if let Some(r) = dict.get::<Rect>(b"FontBBox") {
        let (lo, hi) = (r.y0.min(r.y1) as f32, r.y0.max(r.y1) as f32);
        if hi > lo {
            return (hi * scale, lo * scale);
        }
    }
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    if let Some(procs) = dict.get::<Dict<'_>>(b"CharProcs") {
        for key in procs.keys() {
            let Some(s) = procs.get::<Stream<'_>>(key) else {
                continue;
            };
            let Ok(data) = s.decoded() else { continue };
            let mut ops = Vec::new();
            let mut lx = Lexer::new(&data);
            if lx.next_op(&mut ops) == Some(b"d1") {
                if let [.., Operand::Num(y0), Operand::Num(_), Operand::Num(y1)] = ops.as_slice() {
                    lo = lo.min(y0.min(*y1));
                    hi = hi.max(y0.max(*y1));
                }
            }
        }
    }
    if hi > lo {
        (hi * scale, lo * scale)
    } else {
        (0.0, 0.0)
    }
}
