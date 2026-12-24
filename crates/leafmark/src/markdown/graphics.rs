//! Page background colour (A9.7), the images that count (A7.5) and clusters of vector graphics
//! (`page_chunks` `graphics`, 01 §5.1).

use alloc::vec::Vec;

use crate::geom::Rect;
use crate::stext::model::ImageInfo;
use crate::vector::Drawing;

/// A filled path counts as the page background when it covers the page to within this.
const BACKGROUND_SLACK: f32 = 1.0;
/// Drawings this close are one cluster (`cluster_drawings` x/y tolerance 3).
const CLUSTER_TOLERANCE: f32 = 3.0;

/// The fill colour of a path covering the whole (unrotated) page, if any.
pub fn background_color(drawings: &[Drawing], page: &Rect) -> Option<u32> {
    drawings.iter().find_map(|d| {
        let b = &d.bbox;
        let covers = b.x0 <= page.x0 + BACKGROUND_SLACK
            && b.y0 <= page.y0 + BACKGROUND_SLACK
            && b.x1 >= page.x1 - BACKGROUND_SLACK
            && b.y1 >= page.y1 - BACKGROUND_SLACK;
        if covers {
            d.fill
        } else {
            None
        }
    })
}

/// A7.5: a box counts when both its width and height exceed `limit` × the page's.
pub fn large_enough(r: &Rect, page: &Rect, limit: f32) -> bool {
    r.width() > limit * page.width() && r.height() > limit * page.height()
}

/// The images whose area suppresses text (A7.4), unrotated boxes.
pub fn image_areas(images: &[ImageInfo], page: &Rect, limit: f32) -> Vec<Rect> {
    images
        .iter()
        .map(|i| i.bbox)
        .filter(|b| large_enough(b, page, limit))
        .collect()
}

fn find(p: &mut [usize], mut i: usize) -> usize {
    while p[i] != i {
        p[i] = p[p[i]];
        i = p[i];
    }
    i
}

/// Join neighbouring drawing boxes into clusters; keep clusters large enough to be pictures.
/// `skip(i)` removes drawings that belong elsewhere (background, table rules).
pub fn graphics_clusters(
    drawings: &[Drawing],
    page: &Rect,
    limit: f32,
    skip: &dyn Fn(usize) -> bool,
) -> Vec<Rect> {
    let mut idx: Vec<usize> = (0..drawings.len()).filter(|&i| !skip(i)).collect();
    idx.sort_by(|&a, &b| drawings[a].bbox.y0.total_cmp(&drawings[b].bbox.y0));
    let mut parent: Vec<usize> = (0..idx.len()).collect();
    for i in 0..idx.len() {
        let a = drawings[idx[i]].bbox;
        for j in i + 1..idx.len() {
            let b = drawings[idx[j]].bbox;
            if b.y0 > a.y1 + CLUSTER_TOLERANCE {
                break;
            }
            if b.x0 <= a.x1 + CLUSTER_TOLERANCE && a.x0 <= b.x1 + CLUSTER_TOLERANCE {
                let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                parent[ri] = rj;
            }
        }
    }
    let mut boxes: Vec<Option<Rect>> = alloc::vec![None; idx.len()];
    for i in 0..idx.len() {
        let r = find(&mut parent, i);
        let b = drawings[idx[i]].bbox;
        boxes[r] = Some(boxes[r].map_or(b, |c| c.union(&b)));
    }
    let mut out: Vec<Rect> = boxes
        .into_iter()
        .flatten()
        .filter(|b| large_enough(b, page, limit))
        .collect();
    out.sort_by(|a, b| a.y0.total_cmp(&b.y0).then(a.x0.total_cmp(&b.x0)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_images_do_not_count() {
        let page = Rect::new(0.0, 0.0, 595.0, 842.0);
        assert!(!large_enough(&Rect::new(0.0, 0.0, 20.0, 20.0), &page, 0.05));
        // Width or height at most the limit is enough to ignore it.
        assert!(!large_enough(
            &Rect::new(0.0, 0.0, 300.0, 20.0),
            &page,
            0.05
        ));
        assert!(large_enough(
            &Rect::new(0.0, 0.0, 200.0, 100.0),
            &page,
            0.05
        ));
    }
}
