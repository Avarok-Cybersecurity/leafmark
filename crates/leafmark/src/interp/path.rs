//! Path construction, painting (vector collection) and clipping (§8.5).

use alloc::vec::Vec;

use super::Interp;
use crate::content::Operand;
use crate::geom::{Point, Rect};
use crate::vector::{Drawing, Segment};

/// The current path in page space.
#[derive(Default)]
pub struct PathState {
    segs: Vec<Segment>,
    bbox: Option<Rect>,
    cur: Point,
    start: Point,
    closed: bool,
    /// `W`/`W*` seen: the next painting operator also clips.
    pub clip_pending: bool,
}

impl PathState {
    fn add(&mut self, p: Point) {
        let r = Rect::new(p.x, p.y, p.x, p.y);
        self.bbox = Some(self.bbox.map_or(r, |b| b.union(&r)));
    }
}

impl Interp<'_> {
    pub(super) fn path_op(&mut self, op: &[u8], ops: &[Operand<'_>]) {
        let mut v = [0.0f32; 6];
        let mut n = 0;
        for o in ops {
            if let (Operand::Num(x), true) = (o, n < 6) {
                v[n] = *x;
                n += 1;
            }
        }
        let ctm = self.gs.ctm;
        let keep = self.opts.drawings;
        let p = |i: usize| ctm.apply(v[i], v[i + 1]);
        let ps = &mut self.path;
        match (op, n) {
            (b"m", 2..) => {
                ps.cur = p(0);
                ps.start = ps.cur;
                ps.add(ps.cur);
            }
            (b"l", 2..) => {
                let q = p(0);
                if keep {
                    ps.segs.push(Segment::Line(ps.cur, q));
                }
                ps.add(q);
                ps.cur = q;
            }
            (b"c", 6..) | (b"v", 4..) | (b"y", 4..) => {
                let (c1, c2, e) = match op {
                    b"c" => (p(0), p(2), p(4)),
                    b"v" => (ps.cur, p(0), p(2)),
                    _ => (p(0), p(2), p(2)),
                };
                if keep {
                    ps.segs.push(Segment::Curve(ps.cur, c1, c2, e));
                }
                for q in [c1, c2, e] {
                    ps.add(q);
                }
                ps.cur = e;
            }
            (b"h", _) => {
                if keep && ps.cur != ps.start {
                    ps.segs.push(Segment::Line(ps.cur, ps.start));
                }
                ps.cur = ps.start;
                ps.closed = true;
            }
            (b"re", 4..) => {
                let (x, y, w, h) = (v[0], v[1], v[2], v[3]);
                let q = [
                    ctm.apply(x, y),
                    ctm.apply(x + w, y),
                    ctm.apply(x + w, y + h),
                    ctm.apply(x, y + h),
                ];
                for c in q {
                    ps.add(c);
                }
                if keep {
                    let axis =
                        ctm.m[1] == 0.0 && ctm.m[2] == 0.0 || ctm.m[0] == 0.0 && ctm.m[3] == 0.0;
                    if axis {
                        let r = Rect::new(
                            q[0].x.min(q[2].x),
                            q[0].y.min(q[2].y),
                            q[0].x.max(q[2].x),
                            q[0].y.max(q[2].y),
                        );
                        ps.segs.push(Segment::Rect(r));
                    } else {
                        for i in 0..4 {
                            ps.segs.push(Segment::Line(q[i], q[(i + 1) % 4]));
                        }
                    }
                }
                ps.cur = q[0];
                ps.start = q[0];
                ps.closed = true;
            }
            _ => {}
        }
    }

    pub(super) fn paint(&mut self, op: &[u8]) {
        let path = core::mem::take(&mut self.path);
        let Some(bbox) = path.bbox else { return };
        if path.clip_pending {
            self.gs.clip = self.gs.clip.intersect(&bbox);
        }
        if !self.opts.drawings || op == b"n" {
            return;
        }
        let fill = matches!(op, b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*");
        let stroke = matches!(op, b"S" | b"s" | b"B" | b"B*" | b"b" | b"b*");
        let lw = self.gs.line_width * matrix_scale(&self.gs.ctm.m);
        let half = if stroke { lw / 2.0 } else { 0.0 };
        self.out.drawings.push(Drawing {
            bbox: Rect::new(
                bbox.x0 - half,
                bbox.y0 - half,
                bbox.x1 + half,
                bbox.y1 + half,
            ),
            fill: fill.then_some(self.gs.fill),
            stroke: stroke.then_some(self.gs.stroke),
            fill_opacity: self.gs.fill_alpha,
            stroke_opacity: self.gs.stroke_alpha,
            width: lw,
            closed: path.closed || matches!(op, b"s" | b"b" | b"b*"),
            items: path.segs,
        });
    }
}

fn matrix_scale(m: &[f32; 6]) -> f32 {
    libm::sqrtf((m[0] * m[3] - m[1] * m[2]).abs())
}
