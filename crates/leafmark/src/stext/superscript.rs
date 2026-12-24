//! The superscript bit (measured): a character whose baseline is raised above its line's
//! first baseline by more than a tenth of its own size. It is a span attribute, so a raised
//! run starts a new span even at the same size; size relative to neighbours does not matter.

use super::model::font_flags;
use crate::geom::Point;

/// Rise (in em of the character) above which it is a superscript.
const SUPERSCRIPT_RISE: f32 = 0.1;

/// [`font_flags::SUPERSCRIPT`] if `origin` is raised above `line_start` along `dir`.
pub fn flag(origin: Point, line_start: Point, dir: Point, size: f32) -> u32 {
    let (dx, dy) = (origin.x - line_start.x, origin.y - line_start.y);
    // Positive when raised (page y grows downwards).
    let up = -(dir.x * dy - dir.y * dx);
    if up > size * SUPERSCRIPT_RISE {
        font_flags::SUPERSCRIPT
    } else {
        0
    }
}
