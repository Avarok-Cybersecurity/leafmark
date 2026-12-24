//! Appending characters to spans (a new span on any change of font, size, colour, alpha,
//! superscript or character flags) and synthetic gap spaces, which take the style of the following glyph.

use alloc::sync::Arc;

use super::build::{dot, pen, sub, Builder};
use super::model::{Char, Span};
use super::superscript;
use super::tune::{LARGE_SPACE_FLAG, SIZE_EPS};
use crate::geom::Rect;
use crate::interp::RawChar;

impl Builder<'_> {
    /// Inserts a space between the previous character and `rc`; `large` gaps get their own span.
    pub(super) fn synthetic_space(&mut self, rc: &RawChar, large: bool) {
        let p = self.prev.expect("space needs a previous char");
        let start = pen(&p);
        let gap = dot(sub(rc.origin, start), p.dir);
        let mut sp = *rc;
        sp.c = ' ';
        sp.origin = start;
        sp.adv = gap;
        let end_x = start.x + p.dir.x * gap;
        let end_y = start.y + p.dir.y * gap;
        // Vertical extent from the following glyph's box, shifted onto the space's origin.
        let (oy, ox) = (rc.origin.y - start.y, rc.origin.x - start.x);
        sp.bbox = Rect::new(
            start.x.min(end_x).min(rc.bbox.x0 - ox),
            (rc.bbox.y0 - oy).min(end_y),
            start.x.max(end_x),
            (rc.bbox.y1 - oy).max(end_y),
        );
        if p.dir.y == 0.0 {
            sp.bbox.x0 = start.x.min(end_x);
        }
        if large {
            sp.char_flags |= LARGE_SPACE_FLAG as u16;
        }
        self.add_char(&sp, true);
    }

    pub(super) fn add_char(&mut self, rc: &RawChar, synthetic: bool) {
        if self.block_start.is_none() || self.page.lines.is_empty() {
            self.open_line(rc);
        }
        let ci = self.page.chars.len() as u32;
        self.page.chars.push(Char {
            c: rc.c,
            origin: rc.origin,
            bbox: rc.bbox,
            synthetic,
        });
        let line = self.page.lines.last_mut().expect("open line");
        let font = &self.fonts[rc.font as usize];
        let flags = font.flags | superscript::flag(rc.origin, self.line_start, line.dir, rc.size);
        if line.spans.end > line.spans.start {
            let s = &mut self.page.spans[line.spans.end as usize - 1];
            if (Arc::ptr_eq(&s.font, &font.name) || s.font == font.name)
                && s.flags == flags
                && (s.size - rc.size).abs() < SIZE_EPS
                && s.color == rc.color
                && s.alpha == rc.alpha
                && s.char_flags == rc.char_flags as u32
            {
                s.chars.end = ci + 1;
                s.bbox = s.bbox.include(&rc.bbox);
                return;
            }
        }
        self.page.spans.push(Span {
            size: rc.size,
            flags,
            char_flags: rc.char_flags as u32,
            bidi: 0,
            font: font.name.clone(),
            color: rc.color,
            alpha: rc.alpha,
            ascender: font.ascender,
            descender: font.descender,
            origin: rc.origin,
            bbox: rc.bbox,
            chars: ci..ci + 1,
        });
        line.spans.end = self.page.spans.len() as u32;
    }
}
