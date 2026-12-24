//! Output lines of one column box (measured black-box against the reference's line joiner):
//! every visible span of a horizontal line whose box lies mostly inside the clip (A9.1, A10.3),
//! lines sorted by their bottom edge and joined while consecutive bottoms stay within
//! [`SAME_LINE_TOLERANCE`] (A2.2, also across blocks), spans of a joined line ordered by `x0`,
//! and neighbouring spans of one font and flags that touch merged into one run. Lines are index
//! ranges over one flat piece array; boxes may overlap, so a span can be output twice.

use alloc::vec::Vec;
use core::ops::Range;

use super::frame::{fabs, Frame};
use crate::geom::Rect;
use crate::stext::model::{BlockKind, TextPage};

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

/// A visible, non-blank span of a horizontal line, in the displayed frame.
#[derive(Debug, Clone, Copy)]
struct SrcSpan {
    span: u32,
    bbox: Rect,
}

/// A horizontal MuPDF line with its visible spans.
#[derive(Debug, Clone)]
struct SrcLine {
    spans: Range<u32>,
    bbox: Rect,
    block: u32,
    line_no: u32,
}

/// The page's lines as the line joiner sees them, built once per page.
#[derive(Debug, Clone, Default)]
pub struct LineSource {
    spans: Vec<SrcSpan>,
    lines: Vec<SrcLine>,
}

/// Bottoms of two lines within this many points: one output line.
pub const SAME_LINE_TOLERANCE: f32 = 3.0;
/// A span belongs to a clip when at least this share of its area lies inside.
const CLIP_SHARE: f32 = 0.51;
/// Two touching spans of one font and flags merge when the gap is below this share of the size.
const TOUCH_GAP: f32 = 0.1;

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
                for si in line.spans.clone().filter(|&s| keep[s as usize]) {
                    let s = &page.spans[si as usize];
                    let chars = &page.chars[s.chars.start as usize..s.chars.end as usize];
                    if chars.iter().all(|c| c.c.is_whitespace()) {
                        continue;
                    }
                    let r = frame.rect(&s.bbox);
                    bbox = Some(bbox.map_or(r, |b| b.union(&r)));
                    src.spans.push(SrcSpan { span: si, bbox: r });
                }
                if let Some(bbox) = bbox {
                    src.lines.push(SrcLine {
                        spans: start..src.spans.len() as u32,
                        bbox,
                        block: block.number,
                        line_no: n as u32,
                    });
                }
            }
        }
        src
    }

    /// Boxes of the text blocks (unions of their horizontal lines), for the column finder.
    pub fn block_boxes(&self) -> Vec<(u32, Rect)> {
        let mut out: Vec<(u32, Rect)> = Vec::new();
        for l in &self.lines {
            match out.last_mut() {
                Some((b, r)) if *b == l.block => *r = r.union(&l.bbox),
                _ => out.push((l.block, l.bbox)),
            }
        }
        out
    }
}

fn inside(r: &Rect, clip: &Rect) -> bool {
    let area = r.width() * r.height();
    if area <= 0.0 {
        return r.x0 >= clip.x0 && r.x1 <= clip.x1 && r.y0 >= clip.y0 && r.y1 <= clip.y1;
    }
    let i = r.intersect(clip);
    !i.is_empty() && i.width() * i.height() >= CLIP_SHARE * area
}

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
