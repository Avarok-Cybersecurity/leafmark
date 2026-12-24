//! Column boxes and reading order (A10), measured black-box against the reference's column
//! finder: blocks are taken top to bottom (then left to right); a block joins the first box it
//! overlaps horizontally when the grown box would not overlap any block outside it; otherwise
//! it starts a box. Boxes (and tables) are then ordered top to bottom, a box lying entirely
//! left of its predecessor and overlapping it vertically moving before it. Boxes may overlap.

use alloc::vec::Vec;

use crate::geom::Rect;

/// Something placed in reading order: a column box or a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    /// Index into the page's column boxes.
    Column(u32),
    /// Index into the page's tables.
    Table(u32),
}

/// An item with its displayed box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Item {
    /// Displayed-frame box.
    pub bbox: Rect,
    /// What it is.
    pub kind: ItemKind,
}

fn x_overlap(a: &Rect, b: &Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    !a.intersect(b).is_empty()
}

/// The column boxes of a page from its text blocks' boxes. A block joins the first box it
/// overlaps horizontally when the grown box overlaps no other box, no block still to come and no
/// obstacle (a table); then boxes that overlap horizontally merge while their union overlaps no
/// other box or obstacle.
pub fn column_boxes(blocks: &[Rect], obstacles: &[Rect]) -> Vec<Rect> {
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by(|&a, &b| {
        let (ra, rb) = (&blocks[a], &blocks[b]);
        ra.y0.total_cmp(&rb.y0).then(ra.x0.total_cmp(&rb.x0))
    });
    let blocked = |grown: &Rect, boxes: &[Rect], skip: usize| {
        obstacles.iter().any(|o| overlaps(grown, o))
            || boxes
                .iter()
                .enumerate()
                .any(|(j, o)| j != skip && overlaps(grown, o))
    };
    let mut boxes: Vec<Rect> = Vec::new();
    for (n, &i) in order.iter().enumerate() {
        let b = &blocks[i];
        let pending = &order[n + 1..];
        let target = (0..boxes.len()).find(|&k| {
            let grown = boxes[k].union(b);
            x_overlap(&boxes[k], b)
                && !blocked(&grown, &boxes, k)
                && !pending.iter().any(|&j| overlaps(&grown, &blocks[j]))
        });
        match target {
            Some(k) => boxes[k] = boxes[k].union(b),
            None => boxes.push(*b),
        }
    }
    merge_boxes(&mut boxes, &blocked);
    boxes
}

/// Merge horizontally overlapping boxes whose union is free, until none is left.
fn merge_boxes(boxes: &mut Vec<Rect>, blocked: &impl Fn(&Rect, &[Rect], usize) -> bool) {
    'again: loop {
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                if !x_overlap(&boxes[i], &boxes[j]) {
                    continue;
                }
                let u = boxes[i].union(&boxes[j]);
                let others: Vec<Rect> = boxes
                    .iter()
                    .enumerate()
                    .filter(|&(k, _)| k != i && k != j)
                    .map(|(_, r)| *r)
                    .collect();
                if !blocked(&u, &others, usize::MAX) {
                    boxes[i] = u;
                    boxes.remove(j);
                    continue 'again;
                }
            }
        }
        return;
    }
}

/// Reading order of boxes and tables: top to bottom, then one insertion pass moving an item
/// that lies entirely left of its predecessor, overlapping it vertically, before it.
pub fn reading_order(items: &mut [Item]) {
    items.sort_by(|a, b| {
        a.bbox
            .y0
            .total_cmp(&b.bbox.y0)
            .then(a.bbox.x0.total_cmp(&b.bbox.x0))
    });
    for i in 1..items.len() {
        let mut j = i;
        while j > 0 {
            let (a, b) = (&items[j - 1].bbox, &items[j].bbox);
            if b.y0 < a.y1 && a.y0 < b.y1 && b.x1 <= a.x0 {
                items.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
}

/// A10.2: the next item starts above the previous one's bottom (a column change), rather than
/// below it (stacked).
pub fn is_column_change(prev: &Rect, next: &Rect) -> bool {
    next.y0 < prev.y1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::new(x0, y0, x1, y1)
    }

    #[test]
    fn a_full_width_header_does_not_swallow_the_columns_below() {
        let blocks = [
            r(100.0, 48.0, 598.0, 63.0),
            r(100.0, 88.0, 261.0, 155.0),
            r(320.0, 88.0, 481.0, 155.0),
        ];
        assert_eq!(column_boxes(&blocks, &[]), blocks.to_vec());
    }

    #[test]
    fn blocks_join_across_any_gap_when_nothing_is_in_the_way() {
        let blocks = [r(100.0, 88.0, 315.0, 129.0), r(100.0, 488.0, 315.0, 529.0)];
        assert_eq!(column_boxes(&blocks, &[]), [r(100.0, 88.0, 315.0, 529.0)]);
        // Measured: a block beside a narrow first paragraph first sends the lower one into its
        // own box, then the boxes merge, since their union covers nothing else.
        let a = r(100.0, 88.0, 200.0, 129.0);
        let c = r(250.0, 300.0, 400.0, 320.0);
        let all = a.union(&c).union(&blocks[1]);
        assert_eq!(column_boxes(&[a, blocks[1], c], &[]), [all]);
        // Negative control: as an obstacle (a table) the same rectangle keeps all apart.
        assert_eq!(column_boxes(&[a, blocks[1]], &[c]), [a, blocks[1]]);
    }

    #[test]
    fn a_table_between_two_paragraphs_keeps_them_apart() {
        let blocks = [r(72.0, 88.0, 300.0, 129.0), r(72.0, 228.0, 300.0, 269.0)];
        let table = r(72.0, 150.0, 312.0, 204.0);
        assert_eq!(column_boxes(&blocks, &[table]), blocks.to_vec());
        assert_eq!(column_boxes(&blocks, &[]).len(), 1);
    }

    #[test]
    fn a_block_overlapping_the_next_one_stays_its_own_box() {
        // adam p3: a paragraph overlapping the next one, a tall radical glyph between them.
        let blocks = [
            r(105.0, 116.0, 490.0, 187.0),
            r(382.0, 143.0, 392.0, 179.0),
            r(105.0, 150.0, 490.0, 358.0),
        ];
        assert_eq!(column_boxes(&blocks, &[]), blocks.to_vec());
        // Negative control: without the glyph the overlapping paragraphs join.
        assert_eq!(column_boxes(&[blocks[0], blocks[2]], &[]).len(), 1);
    }

    #[test]
    fn side_by_side_go_left_first_even_if_the_right_one_starts_higher() {
        let mut items = [
            Item {
                bbox: r(320.0, 82.0, 481.0, 142.0),
                kind: ItemKind::Column(0),
            },
            Item {
                bbox: r(100.0, 92.0, 261.0, 152.0),
                kind: ItemKind::Column(1),
            },
        ];
        reading_order(&mut items);
        assert_eq!(items[0].kind, ItemKind::Column(1));
    }
}
