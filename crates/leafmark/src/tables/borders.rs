//! Measured: a group of crossing rules is closed by its bounding box, so a table ruled only
//! inside (booktabs-style horizontals with interior verticals, or the transpose) still gets
//! its outer columns or rows.

use alloc::vec::Vec;

use super::cells::intersections;
use super::edges::{merge, Edge, Edges};
use super::settings::TableSettings;

/// A group's bounding box `(x0, y0, x1, y1)` and its horizontal and vertical rule counts.
type Group = (f32, f32, f32, f32, usize, usize);

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Add the four sides of every connected group of crossing rules.
pub fn close_borders(e: Edges, s: &TableSettings) -> Edges {
    let nh = e.h.len();
    let mut parent: Vec<usize> = (0..nh + e.v.len()).collect();
    for p in intersections(&e, s.intersection_tolerance) {
        let (a, b) = (find(&mut parent, p.h), find(&mut parent, nh + p.v));
        parent[a] = b;
    }
    let mut groups: Vec<Option<Group>> = alloc::vec![None; parent.len()];
    for i in 0..parent.len() {
        let (x0, y0, x1, y1, nv) = match i.checked_sub(nh) {
            None => (e.h[i].a, e.h[i].pos, e.h[i].b, e.h[i].pos, 0),
            Some(v) => (e.v[v].pos, e.v[v].a, e.v[v].pos, e.v[v].b, 1),
        };
        let root = find(&mut parent, i);
        let g = groups[root].get_or_insert((x0, y0, x1, y1, 0, 0));
        *g = (
            g.0.min(x0),
            g.1.min(y0),
            g.2.max(x1),
            g.3.max(y1),
            g.4 + 1 - nv,
            g.5 + nv,
        );
    }
    let (mut h, mut v) = (e.h, e.v);
    // A lone rule, or rules that never cross, close nothing.
    for &(x0, y0, x1, y1, _, _) in groups.iter().flatten().filter(|g| g.4 > 0 && g.5 > 0) {
        h.extend([y0, y1].map(|pos| Edge { pos, a: x0, b: x1 }));
        v.extend([x0, x1].map(|pos| Edge { pos, a: y0, b: y1 }));
    }
    Edges {
        h: merge(h, s),
        v: merge(v, s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn edge(pos: f32, a: f32, b: f32) -> Edge {
        Edge { pos, a, b }
    }

    #[test]
    fn interior_verticals_get_the_outer_sides() {
        let s = TableSettings::new(true);
        let h = vec![edge(100.0, 100.0, 400.0), edge(160.0, 100.0, 400.0)];
        let v = vec![edge(200.0, 100.0, 160.0)];
        let e = close_borders(Edges { h: h.clone(), v }, &s);
        let xs: Vec<f32> = e.v.iter().map(|r| r.pos).collect();
        assert_eq!(xs, [100.0, 200.0, 400.0]);
        // Negative control: horizontals alone cross nothing and stay as they are.
        let e = close_borders(Edges { h, v: vec![] }, &s);
        assert!(e.v.is_empty());
        assert_eq!(e.h.len(), 2);
    }
}
