//! Ruling edges from vector graphics (spec 02 A6.1): stroked lines and rectangles, thin filled
//! rectangles; with `lines`, every rectangle's border. Collinear edges are snapped together and
//! joined into maximal rules.

use alloc::vec::Vec;

use super::settings::TableSettings;
use crate::vector::{Drawing, Segment};

/// An axis-parallel rule: `pos` is y for horizontal rules, x for vertical ones; `[a, b]` the
/// extent along the rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    /// Fixed coordinate.
    pub pos: f32,
    /// Start along the rule.
    pub a: f32,
    /// End along the rule.
    pub b: f32,
}

/// Horizontal and vertical rules of a page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edges {
    /// Horizontal rules, sorted by (y, x0).
    pub h: Vec<Edge>,
    /// Vertical rules, sorted by (x, y0).
    pub v: Vec<Edge>,
}

fn fabs(x: f32) -> f32 {
    if x < 0.0 {
        -x
    } else {
        x
    }
}

fn push(out: &mut Vec<Edge>, pos: f32, a: f32, b: f32) {
    out.push(Edge {
        pos,
        a: a.min(b),
        b: a.max(b),
    });
}

/// Collect raw edges from the drawings.
pub fn raw_edges<'a>(drawings: impl IntoIterator<Item = &'a Drawing>, s: &TableSettings) -> Edges {
    let mut e = Edges::default();
    for d in drawings {
        let stroked = d.stroke.is_some();
        for seg in &d.items {
            match *seg {
                Segment::Line(p, q) if stroked || !s.strict => {
                    if fabs(p.y - q.y) <= s.axis_tolerance {
                        push(&mut e.h, (p.y + q.y) / 2.0, p.x, q.x);
                    } else if fabs(p.x - q.x) <= s.axis_tolerance {
                        push(&mut e.v, (p.x + q.x) / 2.0, p.y, q.y);
                    }
                }
                Segment::Rect(r) => {
                    let thin_h = r.height() <= s.thin_rect;
                    let thin_w = r.width() <= s.thin_rect;
                    if thin_h && !thin_w {
                        push(&mut e.h, (r.y0 + r.y1) / 2.0, r.x0, r.x1);
                    } else if thin_w && !thin_h {
                        push(&mut e.v, (r.x0 + r.x1) / 2.0, r.y0, r.y1);
                    } else if !thin_w && (stroked || !s.strict) {
                        push(&mut e.h, r.y0, r.x0, r.x1);
                        push(&mut e.h, r.y1, r.x0, r.x1);
                        push(&mut e.v, r.x0, r.y0, r.y1);
                        push(&mut e.v, r.x1, r.y0, r.y1);
                    }
                }
                _ => {}
            }
        }
    }
    e
}

/// Snap edges whose fixed coordinate is within `snap` of a cluster to the cluster mean, then
/// join overlapping or nearly touching edges on the same line into one.
pub fn merge(mut edges: Vec<Edge>, s: &TableSettings) -> Vec<Edge> {
    edges.retain(|e| e.b - e.a >= s.min_edge_length || s.min_edge_length <= 0.0);
    edges.sort_by(|x, y| x.pos.total_cmp(&y.pos));
    let mut i = 0;
    while i < edges.len() {
        let mut j = i + 1;
        let mut sum = edges[i].pos;
        while j < edges.len() && edges[j].pos - edges[i].pos <= s.snap_tolerance {
            sum += edges[j].pos;
            j += 1;
        }
        let mean = sum / (j - i) as f32;
        for e in &mut edges[i..j] {
            e.pos = mean;
        }
        i = j;
    }
    edges.sort_by(|x, y| x.pos.total_cmp(&y.pos).then(x.a.total_cmp(&y.a)));
    let mut out: Vec<Edge> = Vec::with_capacity(edges.len());
    for e in edges {
        match out.last_mut() {
            Some(last) if last.pos == e.pos && e.a <= last.b + s.join_tolerance => {
                last.b = last.b.max(e.b);
            }
            _ => out.push(e),
        }
    }
    out
}

/// The merged rules of a page.
pub fn page_edges<'a>(drawings: impl IntoIterator<Item = &'a Drawing>, s: &TableSettings) -> Edges {
    let raw = raw_edges(drawings, s);
    Edges {
        h: merge(raw.h, s),
        v: merge(raw.v, s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Point, Rect};
    use alloc::vec;

    fn drawing(items: Vec<Segment>, fill: Option<u32>, stroke: Option<u32>) -> Drawing {
        Drawing {
            bbox: Rect::default(),
            fill,
            stroke,
            fill_opacity: 1.0,
            stroke_opacity: 1.0,
            width: 1.0,
            closed: false,
            items,
        }
    }

    #[test]
    fn collinear_pieces_join_and_close_lines_snap() {
        let s = TableSettings::new(true);
        let l = |x0, y0, x1, y1| Segment::Line(Point { x: x0, y: y0 }, Point { x: x1, y: y1 });
        let d = drawing(
            vec![l(0.0, 10.0, 50.0, 10.0), l(51.0, 11.0, 100.0, 11.0)],
            None,
            Some(0),
        );
        let e = page_edges(&[d], &s);
        assert_eq!(e.h.len(), 1);
        assert_eq!((e.h[0].a, e.h[0].b), (0.0, 100.0));
        assert!(e.v.is_empty());
    }

    #[test]
    fn strict_ignores_fill_only_backgrounds_but_lines_uses_them() {
        let bg = drawing(
            vec![Segment::Rect(Rect::new(0.0, 0.0, 100.0, 50.0))],
            Some(0xeeeeee),
            None,
        );
        let thin = drawing(
            vec![Segment::Rect(Rect::new(0.0, 60.0, 100.0, 61.0))],
            Some(0),
            None,
        );
        let strict = page_edges(&[bg.clone(), thin.clone()], &TableSettings::new(true));
        assert_eq!((strict.h.len(), strict.v.len()), (1, 0));
        let lines = page_edges(&[bg, thin], &TableSettings::new(false));
        assert_eq!((lines.h.len(), lines.v.len()), (3, 2));
    }
}
