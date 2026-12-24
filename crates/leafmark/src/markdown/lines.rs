//! Output lines of one column box (measured black-box against the reference's line joiner):
//! every visible span of a horizontal line whose box lies mostly inside the clip (A9.1, A10.3),
//! lines sorted by their bottom edge and joined while consecutive bottoms stay within
//! [`SAME_LINE_TOLERANCE`] (A2.2, also across blocks), spans of a joined line ordered by `x0`,
//! and neighbouring spans of one font and flags that touch merged into one run. Lines are index
//! ranges over one flat piece array; boxes may overlap, so a span can be output twice.

use alloc::vec::Vec;
use core::ops::Range;

use super::frame::fabs;
pub use super::line_source::LineSource;
use super::line_source::{inside, SrcSpan};
use crate::geom::Rect;
use crate::stext::model::TextPage;

/// A run of characters of one span; `span == SPACE` separates two runs (a soft space).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    /// Index into [`TextPage::spans`], or [`SPACE`].
    pub span: u32,
    /// First character (index into [`TextPage::chars`]).
    pub start: u32,
    /// One past the last character.
    pub end: u32,
}

/// The run separator in [`Piece::span`]: one space unless whitespace is already there.
pub const SPACE: u32 = u32::MAX;
/// A boundary between touching runs of different fonts or flags: one space only when their
/// markup differs (A3.9).
pub const BREAK: u32 = u32::MAX - 1;
/// A run boundary without a space (a dehyphenation join). Every value from here up is a marker.
pub const JOIN: u32 = u32::MAX - 2;

/// One output line.
#[derive(Debug, Clone, PartialEq)]
pub struct OutLine {
    /// Range into [`PageLines::pieces`].
    pub pieces: Range<u32>,
    /// Displayed-frame box (all visual lines a dehyphenation merged).
    pub bbox: Rect,
    /// Displayed-frame box of the first visual line (spacing rules measure this one).
    pub first: Rect,
    /// MuPDF block number of the line's first span.
    pub block: u32,
    /// Line number of that span within its block.
    pub line_no: u32,
}

/// Output lines of all boxes of a page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageLines {
    /// Every piece.
    pub pieces: Vec<Piece>,
    /// Every line, box by box.
    pub lines: Vec<OutLine>,
}

pub const SAME_LINE_TOLERANCE: f32 = 3.0;
/// Two touching spans of one font and flags merge when the gap is below this share of the size.
const TOUCH_GAP: f32 = 0.1;

struct Cand {
    spans: Range<usize>,
    bbox: Rect,
    block: u32,
    line_no: u32,
}

/// Scratch buffers reused across boxes.
#[derive(Default)]
pub struct Scratch {
    spans: Vec<SrcSpan>,
    cands: Vec<Cand>,
    merged: Vec<SrcSpan>,
}

/// Append the output lines of the box `clip`; returns their range in `out.lines`.
pub fn box_lines(
    page: &TextPage,
    src: &LineSource,
    clip: &Rect,
    out: &mut PageLines,
    s: &mut Scratch,
) -> Range<u32> {
    s.spans.clear();
    s.cands.clear();
    for l in &src.lines {
        if l.bbox.intersect(clip).is_empty() && !inside(&l.bbox, clip) {
            continue;
        }
        let start = s.spans.len();
        let mut bbox: Option<Rect> = None;
        for sp in &src.spans[l.spans.start as usize..l.spans.end as usize] {
            if inside(&sp.bbox, clip) {
                bbox = Some(bbox.map_or(sp.bbox, |b| b.union(&sp.bbox)));
                s.spans.push(*sp);
            }
        }
        if let Some(bbox) = bbox {
            s.cands.push(Cand {
                spans: start..s.spans.len(),
                bbox,
                block: l.block,
                line_no: l.line_no,
            });
        }
    }
    s.cands.sort_by(|a, b| a.bbox.y1.total_cmp(&b.bbox.y1));
    let first = out.lines.len() as u32;
    let mut i = 0;
    while i < s.cands.len() {
        let mut bbox = s.cands[i].bbox;
        let mut j = i + 1;
        while j < s.cands.len() && fabs(s.cands[j].bbox.y1 - bbox.y1) <= SAME_LINE_TOLERANCE {
            bbox = bbox.union(&s.cands[j].bbox);
            j += 1;
        }
        s.merged.clear();
        for c in &s.cands[i..j] {
            s.merged.extend_from_slice(&s.spans[c.spans.clone()]);
        }
        s.merged.sort_by(|a, b| a.bbox.x0.total_cmp(&b.bbox.x0));
        let head = s.merged[0].span;
        let lead = s.cands[i..j]
            .iter()
            .find(|c| s.spans[c.spans.clone()].iter().any(|x| x.span == head))
            .map_or((s.cands[i].block, s.cands[i].line_no), |c| {
                (c.block, c.line_no)
            });
        push_line(page, out, &s.merged, bbox, lead, first);
        i = j;
    }
    first..out.lines.len() as u32
}

fn marker(span: u32) -> Piece {
    Piece {
        span,
        start: 0,
        end: 0,
    }
}

fn push_line(
    page: &TextPage,
    out: &mut PageLines,
    spans: &[SrcSpan],
    bbox: Rect,
    (block, line_no): (u32, u32),
    first_line: u32,
) {
    let cut = (out.lines.len() as u32 > first_line)
        .then(|| out.lines.last())
        .flatten()
        .filter(|l| l.block == block)
        .and_then(|l| {
            let base = l.pieces.start as usize;
            dehyphenate(page, &out.pieces[base..]).map(|(i, e)| (base + i, e))
        });
    if let Some((i, e)) = cut {
        out.pieces.truncate(i + 1);
        out.pieces[i].end = e;
        out.pieces.push(marker(JOIN));
    }
    let start = out.pieces.len() as u32;
    let mut run: Option<(u32, Rect)> = None;
    for sp in spans {
        let s = &page.spans[sp.span as usize];
        run = Some(match run {
            Some((p, r)) => {
                let ps = &page.spans[p as usize];
                let touches = sp.bbox.x0 - r.x1 < TOUCH_GAP * ps.size;
                if touches && ps.font == s.font && ps.flags == s.flags {
                    (sp.span, r.union(&sp.bbox))
                } else {
                    out.pieces.push(marker(if touches { BREAK } else { SPACE }));
                    (sp.span, sp.bbox)
                }
            }
            None => (sp.span, sp.bbox),
        });
        out.pieces.push(Piece {
            span: sp.span,
            start: s.chars.start,
            end: s.chars.end,
        });
    }
    let end = out.pieces.len() as u32;
    if cut.is_some() {
        let prev = out.lines.last_mut().expect("a previous line exists");
        prev.pieces.end = end;
        prev.bbox = prev.bbox.union(&bbox);
    } else {
        out.lines.push(OutLine {
            pieces: start..end,
            bbox,
            first: bbox,
            block,
            line_no,
        });
    }
}

/// A2.8: when the line ends in `-`, the piece holding the hyphen and the character index where
/// it is cut, so that the next line follows without the hyphen and without a space.
fn dehyphenate(page: &TextPage, line: &[Piece]) -> Option<(usize, u32)> {
    for i in (0..line.len()).rev() {
        if line[i].span >= JOIN {
            continue;
        }
        let chars = &page.chars[line[i].start as usize..line[i].end as usize];
        match chars.iter().rposition(|c| !c.c.is_whitespace()) {
            None => continue,
            Some(k) if chars[k].c == '-' => return Some((i, line[i].start + k as u32)),
            Some(_) => return None,
        }
    }
    None
}
