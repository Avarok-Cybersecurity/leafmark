//! Rule intersections → smallest enclosed cells → tables (connected groups of cells) → grids.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use super::edges::Edges;
use super::settings::TableSettings;
use super::{GridCell, TableGrid};
use crate::geom::Rect;

/// An intersection of horizontal rule `h` and vertical rule `v`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pt {
    pub(super) h: usize,
    pub(super) v: usize,
}

/// A cell as four corner keys `(h_top, h_bottom, v_left, v_right)`.
type CellKey = (usize, usize, usize, usize);

pub(super) fn intersections(e: &Edges, tol: f32) -> Vec<Pt> {
    let mut pts = Vec::new();
    for (hi, h) in e.h.iter().enumerate() {
        for (vi, v) in e.v.iter().enumerate() {
            let x_ok = v.pos >= h.a - tol && v.pos <= h.b + tol;
            let y_ok = h.pos >= v.a - tol && h.pos <= v.b + tol;
            if x_ok && y_ok {
                pts.push(Pt { h: hi, v: vi });
            }
        }
    }
    pts
}

fn find_cells(e: &Edges, pts: &[Pt]) -> Vec<CellKey> {
    let mut on_h: Vec<Vec<usize>> = vec![Vec::new(); e.h.len()];
    let mut on_v: Vec<Vec<usize>> = vec![Vec::new(); e.v.len()];
    let mut exists = BTreeMap::new();
    for p in pts {
        on_h[p.h].push(p.v);
        on_v[p.v].push(p.h);
        exists.insert((p.h, p.v), ());
    }
    // Rules are sorted by position, so index order is coordinate order.
    for l in on_h.iter_mut().chain(on_v.iter_mut()) {
        l.sort_unstable();
    }
    let mut cells = Vec::new();
    for p in pts {
        let rights = on_h[p.h].iter().filter(|&&v| v > p.v);
        'found: for &d in on_v[p.v].iter().filter(|&&h| h > p.h) {
            for &r in rights.clone() {
                // Each rule is one continuous merged segment, so the corners are linked.
                if exists.contains_key(&(d, r)) {
                    cells.push((p.h, d, p.v, r));
                    break 'found;
                }
            }
        }
    }
    cells
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Group cells that share a corner.
fn group(cells: &[CellKey]) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..cells.len()).collect();
    let mut owner: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (i, &(t, b, l, r)) in cells.iter().enumerate() {
        for k in [(t, l), (t, r), (b, l), (b, r)] {
            match owner.get(&k) {
                Some(&j) => {
                    let (a, c) = (find(&mut parent, i), find(&mut parent, j));
                    parent[a] = c;
                }
                None => {
                    owner.insert(k, i);
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..cells.len() {
        let root = find(&mut parent, i);
        groups.entry(root).or_default().push(i);
    }
    groups.into_values().collect()
}

fn grid(e: &Edges, cells: &[CellKey], members: &[usize]) -> TableGrid {
    let mut ys: Vec<f32> = Vec::new();
    let mut xs: Vec<f32> = Vec::new();
    for &i in members {
        let (t, b, l, r) = cells[i];
        ys.extend([e.h[t].pos, e.h[b].pos]);
        xs.extend([e.v[l].pos, e.v[r].pos]);
    }
    for v in [&mut xs, &mut ys] {
        v.sort_by(f32::total_cmp);
        v.dedup();
    }
    let idx = |v: &[f32], x: f32| v.iter().position(|&p| p == x).unwrap_or(0) as u32;
    let mut out: Vec<GridCell> = members
        .iter()
        .map(|&i| {
            let (t, b, l, r) = cells[i];
            let bbox = Rect::new(e.v[l].pos, e.h[t].pos, e.v[r].pos, e.h[b].pos);
            let (row, col) = (idx(&ys, bbox.y0), idx(&xs, bbox.x0));
            let rows = idx(&ys, bbox.y1) - row;
            let cols = idx(&xs, bbox.x1) - col;
            GridCell {
                row,
                col,
                rows,
                cols,
                bbox,
            }
        })
        .collect();
    out.sort_by_key(|c| (c.row, c.col));
    let bbox = Rect::new(xs[0], ys[0], xs[xs.len() - 1], ys[ys.len() - 1]);
    TableGrid {
        bbox,
        xs,
        ys,
        cells: out,
    }
}

/// Every table grid formed by the rules, top to bottom.
pub fn find_grids(e: &Edges, s: &TableSettings) -> Vec<TableGrid> {
    let pts = intersections(e, s.intersection_tolerance);
    let cells = find_cells(e, &pts);
    let mut grids: Vec<TableGrid> = group(&cells)
        .into_iter()
        .filter(|m| m.len() >= s.min_cells)
        .map(|m| grid(e, &cells, &m))
        .filter(|g| g.ys.len() > s.min_rows && g.xs.len() > s.min_cols)
        .collect();
    grids.sort_by(|a, b| {
        a.bbox
            .y0
            .total_cmp(&b.bbox.y0)
            .then(a.bbox.x0.total_cmp(&b.bbox.x0))
    });
    grids
}
