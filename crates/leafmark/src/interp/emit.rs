//! Character emission: Unicode expansion, boxes, clipping and ActualText capture.

use crate::font::uni::Uni;
use crate::geom::{Point, Rect};
use crate::options::flags as F;
use crate::stext::model::char_flags as CF;

use super::{Interp, RawChar};

impl Interp<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_glyph(
        &mut self,
        font: &crate::font::Font,
        uni: Uni,
        fallback: u32,
        o: Point,
        ux: Point,
        uy: Point,
        dir: Point,
        size: f32,
        (w0, asc, desc): (f32, f32, f32),
        (fidx, color, alpha, mut cflags): (u16, u32, u8, u16),
    ) {
        let one = [match uni {
            Uni::Char(c) => c,
            Uni::None => {
                if self.opts.has(F::TEXT_CID_FOR_UNKNOWN_UNICODE) {
                    cflags |= CF::UNICODE_IS_CID as u16;
                    char::from_u32(fallback).unwrap_or('\u{FFFD}')
                } else {
                    '\u{FFFD}'
                }
            }
            Uni::Pool(..) => '\0',
        }];
        let pooled = font.pool.get(uni);
        let n = if pooled.is_empty() {
            1
        } else {
            pooled.chars().count()
        };
        let mut chars = pooled.chars();
        for k in 0..n {
            let c = if pooled.is_empty() {
                one[0]
            } else {
                chars.next().unwrap_or(' ')
            };
            let (x0, x1) = (w0 * k as f32 / n as f32, w0 * (k + 1) as f32 / n as f32);
            let p = |ex: f32, ey: f32| Point {
                x: o.x + ux.x * ex + uy.x * ey,
                y: o.y + ux.y * ex + uy.y * ey,
            };
            let q = [p(x0, desc), p(x1, desc), p(x0, asc), p(x1, asc)];
            let bbox = q
                .iter()
                .skip(1)
                .fold(Rect::new(q[0].x, q[0].y, q[0].x, q[0].y), |r, pt| {
                    Rect::new(
                        r.x0.min(pt.x),
                        r.y0.min(pt.y),
                        r.x1.max(pt.x),
                        r.y1.max(pt.y),
                    )
                });
            let origin = p(x0, 0.0);
            let rc = RawChar {
                c,
                origin,
                bbox,
                dir,
                adv: (x1 - x0) * libm::sqrtf(ux.x * ux.x + ux.y * ux.y),
                size,
                font: fidx,
                color,
                alpha,
                char_flags: cflags,
            };
            self.push_char(rc);
        }
    }

    fn push_char(&mut self, rc: RawChar) {
        if self
            .marked
            .capture(&rc, self.opts.has(F::TEXT_IGNORE_ACTUALTEXT))
        {
            return;
        }
        if !self.visible(&ink_box(&rc)) {
            return;
        }
        self.out.chars.push(rc);
    }

    pub(crate) fn visible(&self, b: &Rect) -> bool {
        let hit = |r: &Rect| b.x1 >= r.x0 && b.x0 <= r.x1 && b.y1 >= r.y0 && b.y0 <= r.y1;
        if !hit(&self.page_box) {
            return false;
        }
        if self.opts.has(F::TEXT_CLIP) && !hit(&self.gs.clip) {
            return false;
        }
        match &self.opts.clip {
            Some(c) => hit(c),
            None => true,
        }
    }
}

/// The box tested against the clip: whitespace has no ink, so only its baseline segment counts
/// (measured: a space whose em box crosses the clip edge but whose baseline does not is dropped).
pub(crate) fn ink_box(rc: &RawChar) -> Rect {
    if !rc.c.is_whitespace() {
        return rc.bbox;
    }
    let (ex, ey) = (
        rc.origin.x + rc.dir.x * rc.adv,
        rc.origin.y + rc.dir.y * rc.adv,
    );
    Rect::new(
        rc.origin.x.min(ex),
        rc.origin.y.min(ey),
        rc.origin.x.max(ex),
        rc.origin.y.max(ey),
    )
}
