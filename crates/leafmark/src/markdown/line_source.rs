//! The page's horizontal lines with their visible, non-blank spans in the displayed frame,
//! built once per page and clipped per column box.

use alloc::vec::Vec;
use core::ops::Range;

use super::chars::is_white;
use super::frame::Frame;
use crate::geom::Rect;
use crate::stext::model::{BlockKind, TextPage};

/// A visible, non-blank span of a horizontal line, in the displayed frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct SrcSpan {
    pub(super) span: u32,
    pub(super) bbox: Rect,
}

/// A horizontal MuPDF line with its visible spans.
#[derive(Debug, Clone)]
pub(super) struct SrcLine {
    pub(super) spans: Range<u32>,
    pub(super) bbox: Rect,
    /// The bbox with blank spans too: what the column finder sees.
    pub(super) full: Rect,
    pub(super) block: u32,
    pub(super) line_no: u32,
}

/// The page's lines as the line joiner sees them, built once per page.
#[derive(Debug, Clone, Default)]
pub struct LineSource {
    pub(super) spans: Vec<SrcSpan>,
    pub(super) lines: Vec<SrcLine>,
}

/// Bottoms of two lines within this many points: one output line.
/// A span belongs to a clip when at least this share of its area lies inside.
const CLIP_SHARE: f32 = 0.51;
impl LineSource {
    /// Collect the horizontal lines' visible, non-blank spans.
    pub fn new(page: &TextPage, frame: &Frame, keep: &[bool]) -> Self {
        let mut src = Self::default();
        for block in &page.blocks {
            let BlockKind::Text(range) = &block.kind else {
                continue;
            };
            for (n, li) in range.clone().enumerate() {
                let line = &page.lines[li as usize];
                if !frame.is_horizontal_ltr(line.wmode, line.dir) {
                    continue;
                }
                let start = src.spans.len() as u32;
                let mut bbox: Option<Rect> = None;
                let mut full: Option<Rect> = None;
                for si in line.spans.clone().filter(|&s| keep[s as usize]) {
                    let s = &page.spans[si as usize];
                    let chars = &page.chars[s.chars.start as usize..s.chars.end as usize];
                    let r = frame.rect(&s.bbox);
                    full = Some(full.map_or(r, |b| b.union(&r)));
                    if chars.iter().all(|c| is_white(c.c)) {
                        continue;
                    }
                    bbox = Some(bbox.map_or(r, |b| b.union(&r)));
                    src.spans.push(SrcSpan { span: si, bbox: r });
                }
                if let (Some(bbox), Some(full)) = (bbox, full) {
                    src.lines.push(SrcLine {
                        spans: start..src.spans.len() as u32,
                        bbox,
                        full,
                        block: block.number,
                        line_no: n as u32,
                    });
                }
            }
        }
        src
    }

    /// Boxes of the text blocks (unions of their horizontal lines with any text, blank spans
    /// included), for the column finder.
    pub fn block_boxes(&self) -> Vec<(u32, Rect)> {
        let mut out: Vec<(u32, Rect)> = Vec::new();
        for l in &self.lines {
            match out.last_mut() {
                Some((b, r)) if *b == l.block => *r = r.union(&l.full),
                _ => out.push((l.block, l.full)),
            }
        }
        out
    }
}

/// The span `r` belongs to `clip`.
pub(super) fn inside(r: &Rect, clip: &Rect) -> bool {
    let area = r.width() * r.height();
    if area <= 0.0 {
        return r.x0 >= clip.x0 && r.x1 <= clip.x1 && r.y0 >= clip.y0 && r.y1 <= clip.y1;
    }
    let i = r.intersect(clip);
    !i.is_empty() && i.width() * i.height() >= CLIP_SHARE * area
}
