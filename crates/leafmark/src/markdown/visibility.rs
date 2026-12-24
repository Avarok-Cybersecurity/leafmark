//! Which spans take part (A3.11 alpha/invisible, A9.6 margins, A9.7 background colour, A6.8
//! table text, A7.4 text over images) and fake-bold de-duplication (A3.8).

use alloc::vec;
use alloc::vec::Vec;

use super::frame::{fabs, Frame};
use crate::geom::Rect;
use crate::stext::model::{char_flags, TextPage};

/// Per-page inputs of the visibility rules.
#[derive(Debug, Clone, Copy)]
pub struct VisibilityRules<'a> {
    /// Displayed frame.
    pub frame: Frame,
    /// The considered area of the displayed page (page rectangle minus margins).
    pub clip: Rect,
    /// Detected page background colour, when `detect_bg_color` found one.
    pub background: Option<u32>,
    /// `ignore_alpha`.
    pub ignore_alpha: bool,
    /// Areas whose text is not body text (tables, external table headers, images), unrotated.
    pub exclusions: &'a [Rect],
}

fn center_in(r: &Rect, areas: &[Rect]) -> bool {
    let (cx, cy) = ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0);
    areas
        .iter()
        .any(|a| cx >= a.x0 && cx <= a.x1 && cy >= a.y0 && cy <= a.y1)
}

/// A3.11: render mode 3 (neither filled nor stroked, alpha 0) is always dropped; other
/// alpha-0 text only when `ignore_alpha` is false.
pub fn alpha_visible(alpha: u8, cflags: u32, ignore_alpha: bool) -> bool {
    let painted = cflags & (char_flags::FILLED | char_flags::STROKED) != 0;
    alpha != 0 || (ignore_alpha && painted)
}

/// A9.6: a span takes part when its displayed box overlaps the considered area (open choice:
/// overlap rather than containment, see the design note).
pub fn inside_clip(displayed: &Rect, clip: &Rect) -> bool {
    !displayed.intersect(clip).is_empty()
}

/// The keep mask over [`TextPage::spans`], before fake-bold de-duplication.
pub fn keep_mask(page: &TextPage, r: &VisibilityRules<'_>) -> Vec<bool> {
    page.spans
        .iter()
        .map(|s| {
            alpha_visible(s.alpha, s.char_flags, r.ignore_alpha)
                && r.background != Some(s.color)
                && inside_clip(&r.frame.rect(&s.bbox), &r.clip)
                && !center_in(&s.bbox, r.exclusions)
        })
        .collect()
}

fn same_text(page: &TextPage, a: usize, b: usize) -> bool {
    let (sa, sb) = (&page.spans[a], &page.spans[b]);
    let ca = &page.chars[sa.chars.start as usize..sa.chars.end as usize];
    let cb = &page.chars[sb.chars.start as usize..sb.chars.end as usize];
    ca.len() == cb.len() && ca.iter().zip(cb).all(|(x, y)| x.c == y.c)
}

/// Largest origin offset between two copies of fake-bold text, in points.
const FAKE_BOLD_DX: f32 = 1.0;
/// Largest baseline difference between two copies.
const FAKE_BOLD_DY: f32 = 0.5;

/// A3.8: identical text drawn twice at (almost) the same origin is printed once, as bold.
/// Clears `keep` for the later copy and returns the "fake bold" mask for the kept one.
pub fn dedupe_fake_bold(page: &TextPage, keep: &mut [bool]) -> Vec<bool> {
    let mut bold = vec![false; page.spans.len()];
    let mut order: Vec<usize> = (0..page.spans.len()).filter(|&i| keep[i]).collect();
    let o = |i: usize| page.spans[i].origin;
    order.sort_by(|&a, &b| o(a).y.total_cmp(&o(b).y).then(o(a).x.total_cmp(&o(b).x)));
    for (n, &i) in order.iter().enumerate() {
        if !keep[i] {
            continue;
        }
        for &j in &order[n + 1..] {
            if o(j).y - o(i).y > FAKE_BOLD_DY {
                break;
            }
            let si = &page.spans[i];
            let sj = &page.spans[j];
            if keep[j]
                && fabs(o(j).x - o(i).x) <= FAKE_BOLD_DX
                && fabs(si.size - sj.size) <= 0.01
                && !si.chars.is_empty()
                && same_text(page, i, j)
            {
                keep[j] = false;
                bold[i] = true;
            }
        }
    }
    bold
}
