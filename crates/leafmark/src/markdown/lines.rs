//! Output lines from MuPDF blocks: horizontal lines only (A9.1), visible spans only, lines on
//! one baseline re-joined with a space (A2.2), ordered by baseline then x (A10.3), and
//! dehyphenated (A2.8). Lines are index ranges over one flat piece array.

use alloc::vec::Vec;
use core::ops::Range;

use super::frame::{fabs, Frame};
use crate::geom::Rect;
use crate::stext::model::{BlockKind, TextPage};

/// A run of characters of one span; `span == SPACE` is a literal joining space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    /// Index into [`TextPage::spans`], or [`SPACE`].
    pub span: u32,
    /// First character (index into [`TextPage::chars`]).
    pub start: u32,
    /// One past the last character.
    pub end: u32,
}

/// The joining-space marker in [`Piece::span`].
pub const SPACE: u32 = u32::MAX;

/// One output line.
#[derive(Debug, Clone, PartialEq)]
pub struct OutLine {
    /// Range into [`PageLines::pieces`].
    pub pieces: Range<u32>,
    /// Displayed-frame box (all visual lines a dehyphenation merged).
    pub bbox: Rect,
    /// Displayed-frame box of the first visual line (spacing rules measure this one).
    pub first: Rect,
    /// Index into [`PageLines::blocks`].
    pub block: u32,
    /// Position of the line's first MuPDF line within its block.
    pub line_no: u32,
}

/// One MuPDF block that kept at least one line.
#[derive(Debug, Clone, PartialEq)]
pub struct OutBlock {
    /// Range into [`PageLines::lines`].
    pub lines: Range<u32>,
    /// Displayed-frame box.
    pub bbox: Rect,
    /// The MuPDF block number.
    pub number: u32,
}

/// The page's output lines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageLines {
    /// Every piece.
    pub pieces: Vec<Piece>,
    /// Every line, block by block.
    pub lines: Vec<OutLine>,
    /// Every block with lines.
    pub blocks: Vec<OutBlock>,
}

struct Cand {
    pieces: Range<usize>,
    bbox: Rect,
    baseline: f32,
    line_no: u32,
}

/// Two lines share a baseline when their baselines differ by at most this fraction of the
/// smaller line height (open choice, see the design note).
const SAME_BASELINE: f32 = 0.2;

fn chars_of<'a>(page: &'a TextPage, p: &Piece) -> &'a [crate::stext::model::Char] {
    &page.chars[p.start as usize..p.end as usize]
}

/// Build the output lines.
pub fn build_lines(page: &TextPage, frame: &Frame, keep: &[bool]) -> PageLines {
    let mut out = PageLines::default();
    let mut raw: Vec<Piece> = Vec::new();
    let mut cands: Vec<Cand> = Vec::new();
    for block in &page.blocks {
        let BlockKind::Text(range) = &block.kind else {
            continue;
        };
        raw.clear();
        cands.clear();
        for (n, li) in range.clone().enumerate() {
            let line = &page.lines[li as usize];
            if !frame.is_horizontal_ltr(line.wmode, line.dir) {
                continue;
            }
            let start = raw.len();
            let mut bbox: Option<Rect> = None;
            let mut baseline = 0.0;
            for si in line.spans.clone().filter(|&s| keep[s as usize]) {
                let s = &page.spans[si as usize];
                let r = frame.rect(&s.bbox);
                if bbox.is_none() {
                    baseline = frame.point(s.origin).y;
                }
                bbox = Some(bbox.map_or(r, |b| b.union(&r)));
                raw.push(Piece {
                    span: si,
                    start: s.chars.start,
                    end: s.chars.end,
                });
            }
            let blank = raw[start..]
                .iter()
                .all(|p| chars_of(page, p).iter().all(|c| c.c.is_whitespace()));
            match bbox {
                Some(bbox) if !blank => cands.push(Cand {
                    pieces: start..raw.len(),
                    bbox,
                    baseline,
                    line_no: n as u32,
                }),
                _ => raw.truncate(start),
            }
        }
        if cands.is_empty() {
            continue;
        }
        cands.sort_by(|a, b| {
            a.baseline
                .total_cmp(&b.baseline)
                .then(a.bbox.x0.total_cmp(&b.bbox.x0))
        });
        push_block(page, &mut out, &raw, &mut cands, block.number);
    }
    out
}

fn push_block(
    page: &TextPage,
    out: &mut PageLines,
    raw: &[Piece],
    cands: &mut [Cand],
    number: u32,
) {
    let block = out.blocks.len() as u32;
    let first_line = out.lines.len() as u32;
    let mut i = 0;
    while i < cands.len() {
        // A2.2: lines on one baseline become one line, left to right, joined by a space.
        let mut j = i + 1;
        while j < cands.len() && same_baseline(&cands[i], &cands[j]) {
            j += 1;
        }
        cands[i..j].sort_by(|a, b| a.bbox.x0.total_cmp(&b.bbox.x0));
        let start = out.pieces.len() as u32;
        let mut bbox = cands[i].bbox;
        for (k, c) in cands[i..j].iter().enumerate() {
            if k > 0 {
                out.pieces.push(Piece {
                    span: SPACE,
                    start: 0,
                    end: 0,
                });
            }
            out.pieces.extend_from_slice(&raw[c.pieces.clone()]);
            bbox = bbox.union(&c.bbox);
        }
        let line_no = cands[i..j].iter().map(|c| c.line_no).min().unwrap_or(0);
        let end = out.pieces.len() as u32;
        let joins_previous = out.lines.len() as u32 > first_line && {
            let prev = out.lines.last().map(|l| l.pieces.clone()).unwrap_or(0..0);
            dehyphenate(page, &mut out.pieces[prev.start as usize..start as usize])
        };
        if joins_previous {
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
        i = j;
    }
    let lines = first_line..out.lines.len() as u32;
    let bbox = out.lines[lines.start as usize..]
        .iter()
        .fold(out.lines[lines.start as usize].bbox, |b, l| {
            b.union(&l.bbox)
        });
    out.blocks.push(OutBlock {
        lines,
        bbox,
        number,
    });
}

fn same_baseline(a: &Cand, b: &Cand) -> bool {
    let h = a.bbox.height().min(b.bbox.height());
    fabs(a.baseline - b.baseline) <= SAME_BASELINE * h
}

/// A2.8: when the line ends in `-`, drop the hyphen (and anything after it) so the next line
/// can be appended without a space. Returns whether it did.
fn dehyphenate(page: &TextPage, line: &mut [Piece]) -> bool {
    for i in (0..line.len()).rev() {
        if line[i].span == SPACE {
            return false;
        }
        let chars = chars_of(page, &line[i]);
        match chars.iter().rposition(|c| !c.c.is_whitespace()) {
            None => continue,
            Some(k) if chars[k].c == '-' => {
                line[i].end = line[i].start + k as u32;
                for p in &mut line[i + 1..] {
                    p.end = p.start;
                }
                return true;
            }
            Some(_) => return false,
        }
    }
    false
}
