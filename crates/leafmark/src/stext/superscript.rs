//! The superscript bit: a span smaller than the line's largest and raised above its baseline.

use super::model::{font_flags, Span};
use crate::geom::Point;

/// Sets [`font_flags::SUPERSCRIPT`] on qualifying spans of one line.
pub fn mark(spans: &mut [Span], dir: Point) {
    let Some(big) = spans.iter().max_by(|a, b| a.size.total_cmp(&b.size)) else {
        return;
    };
    let (size, o) = (big.size, big.origin);
    for s in spans.iter_mut() {
        let d = Point {
            x: s.origin.x - o.x,
            y: s.origin.y - o.y,
        };
        // Positive when raised (page y grows downwards).
        let up = -(dir.x * d.y - dir.y * d.x);
        if s.size < size * 0.95 && up > size * 0.1 {
            s.flags |= font_flags::SUPERSCRIPT;
        }
    }
}
