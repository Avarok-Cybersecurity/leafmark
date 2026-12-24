//! Column regions and reading order (A10). Open choice (design note): a region is a vertical
//! chain of items, each item joining the region whose bottom item it overlaps horizontally and
//! lies close below; an item overlapping several regions' bottoms (it spans columns) starts a
//! new region. Regions are emitted top to bottom, side-by-side ones left first.

use alloc::vec::Vec;

use crate::geom::Rect;

/// Something placed in reading order: a text block or a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    /// Index into the page's output blocks.
    Block(u32),
    /// Index into the page's tables.
    Table(u32),
}

/// An item with its displayed box and typical line height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Item {
    /// Displayed-frame box.
    pub bbox: Rect,
    /// Typical line height inside the item.
    pub unit: f32,
    /// What it is.
    pub kind: ItemKind,
}

/// A region: items top to bottom.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    /// Indices into the item list, in emission order.
    pub items: Vec<usize>,
    /// Union of the items.
    pub bbox: Rect,
}

/// The largest vertical gap, in units of line height, inside one region.
const REGION_GAP_UNITS: f32 = 3.0;
/// How far, as a fraction of a column item's width, a wider item above may reach past it and
/// still continue the same region.
const COLUMN_WIDTH_SLACK: f32 = 0.25;

fn x_overlap(a: &Rect, b: &Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1
}

/// Group items into ordered regions.
pub fn regions(items: &[Item]) -> Vec<Region> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| {
        let (ra, rb) = (&items[a].bbox, &items[b].bbox);
        ra.y0.total_cmp(&rb.y0).then(ra.x0.total_cmp(&rb.x0))
    });
    let in_column: Vec<bool> = items.iter().map(|it| has_side_partner(items, it)).collect();
    let mut regs: Vec<(Region, usize)> = Vec::new();
    for &i in &order {
        let it = &items[i];
        let mut fits = regs.iter().enumerate().filter(|(_, (_, last))| {
            let l = &items[*last];
            x_overlap(&l.bbox, &it.bbox)
                && it.bbox.y0 - l.bbox.y1 <= REGION_GAP_UNITS * l.unit.max(it.unit)
                && !(in_column[i] && spans_beyond(&l.bbox, &it.bbox))
        });
        let first = fits.next().map(|(r, _)| r);
        let target = if fits.next().is_some() { None } else { first };
        match target {
            Some(r) => {
                let (reg, last) = &mut regs[r];
                reg.items.push(i);
                reg.bbox = reg.bbox.union(&it.bbox);
                *last = i;
            }
            None => regs.push((
                Region {
                    items: alloc::vec![i],
                    bbox: it.bbox,
                },
                i,
            )),
        }
    }
    let mut out: Vec<Region> = regs.into_iter().map(|(r, _)| r).collect();
    side_by_side_left_first(&mut out);
    out
}

/// Another item sits beside this one: vertical overlap, no horizontal overlap.
fn has_side_partner(items: &[Item], it: &Item) -> bool {
    items
        .iter()
        .any(|o| o.bbox.y0 < it.bbox.y1 && it.bbox.y0 < o.bbox.y1 && !x_overlap(&o.bbox, &it.bbox))
}

/// `wide` reaches well past `narrow` on either side (a full-width item above a column): the
/// column starts its own region rather than continuing the full-width one.
fn spans_beyond(wide: &Rect, narrow: &Rect) -> bool {
    let tol = COLUMN_WIDTH_SLACK * narrow.width();
    wide.x0 < narrow.x0 - tol || wide.x1 > narrow.x1 + tol
}

/// One insertion pass: a region overlapping its predecessor vertically and lying entirely to its
/// left moves before it (a left column comes first even when the right one starts higher).
fn side_by_side_left_first(regs: &mut [Region]) {
    for i in 1..regs.len() {
        let mut j = i;
        while j > 0 {
            let (a, b) = (&regs[j - 1].bbox, &regs[j].bbox);
            if b.y0 < a.y1 && a.y0 < b.y1 && b.x1 <= a.x0 {
                regs.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
}

/// A10.2: the next region starts above the previous one's bottom (a column change), rather
/// than below it (stacked).
pub fn is_column_change(prev: &Rect, next: &Rect) -> bool {
    next.y0 < prev.y1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(x0: f32, y0: f32, x1: f32, y1: f32, n: u32) -> Item {
        Item {
            bbox: Rect::new(x0, y0, x1, y1),
            unit: 13.0,
            kind: ItemKind::Block(n),
        }
    }

    #[test]
    fn two_columns_with_header_and_footer() {
        let items = [
            item(300.0, 100.0, 500.0, 300.0, 2), // column 2
            item(50.0, 50.0, 500.0, 63.0, 0),    // header
            item(50.0, 100.0, 250.0, 300.0, 1),  // column 1
            item(250.0, 750.0, 350.0, 763.0, 3), // footer
        ];
        let r = regions(&items);
        let kinds: Vec<Vec<ItemKind>> = r
            .iter()
            .map(|g| g.items.iter().map(|&i| items[i].kind).collect())
            .collect();
        let one = |n| alloc::vec![ItemKind::Block(n)];
        // The columns sit under the full-width header, so each starts its own region.
        assert_eq!(kinds, [one(0), one(1), one(2), one(3)]);
        assert!(!is_column_change(&r[0].bbox, &r[1].bbox));
        assert!(is_column_change(&r[1].bbox, &r[2].bbox));
        assert!(!is_column_change(&r[2].bbox, &r[3].bbox));
    }

    #[test]
    fn side_by_side_columns_go_left_first_even_if_the_right_one_starts_higher() {
        let items = [
            item(300.0, 99.0, 500.0, 300.0, 1),
            item(50.0, 100.0, 250.0, 300.0, 0),
        ];
        let r = regions(&items);
        assert_eq!(items[r[0].items[0]].kind, ItemKind::Block(0));
    }
}
