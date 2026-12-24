//! Appending characters to spans (new span on any style change) and synthetic spaces.

use alloc::sync::Arc;

use super::build::{dot, sub, Builder};
use super::model::{char_flags as CF, Char, Span};
use super::tune::SIZE_EPS;
use crate::geom::{Point, Rect};
use crate::interp::RawChar;

impl Builder<'_> {
    pub(super) fn synthetic_space(&mut self, rc: &RawChar) {
        let p = self.prev.expect("space needs a previous char");
        let start = Point {
            x: p.origin.x + p.dir.x * p.adv,
            y: p.origin.y + p.dir.y * p.adv,
        };
        let gap = dot(sub(rc.origin, start), p.dir);
        let mut sp = p;
        sp.c = ' ';
        sp.origin = start;
        sp.adv = gap;
        let (dx, dy) = (p.dir.x * gap, p.dir.y * gap);
        sp.bbox = Rect::new(
            (p.bbox.x0 + p.dir.x * p.adv).min(start.x + dx),
            p.bbox.y0,
            (start.x + dx).max(start.x),
            p.bbox.y1.max(p.bbox.y1 + dy),
        );
        sp.char_flags |= CF::SYNTHETIC as u16;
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
        let style =
            rc.char_flags as u32 & !(CF::SYNTHETIC | CF::UNICODE_IS_CID | CF::UNICODE_IS_GID);
        let same = line.spans.end > line.spans.start && {
            let s = &self.page.spans[line.spans.end as usize - 1];
            Arc::ptr_eq(&s.font, &font.name)
                && (s.size - rc.size).abs() < SIZE_EPS
                && s.color == rc.color
                && s.alpha == rc.alpha
                && (s.char_flags & !(CF::SYNTHETIC | CF::UNICODE_IS_CID | CF::UNICODE_IS_GID))
                    == style
        };
        if same || synthetic {
            if let Some(s) = self
                .page
                .spans
                .get_mut(line.spans.end.wrapping_sub(1) as usize)
                .filter(|_| line.spans.end > line.spans.start)
            {
                s.chars.end = ci + 1;
                s.bbox = s.bbox.union(&rc.bbox);
                s.char_flags |= rc.char_flags as u32 & (CF::UNICODE_IS_CID | CF::UNICODE_IS_GID);
                return;
            }
        }
        let sz = rc.size;
        self.page.spans.push(Span {
            size: sz,
            flags: font.flags,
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
