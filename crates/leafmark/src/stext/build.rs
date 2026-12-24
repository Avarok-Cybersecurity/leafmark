//! Grouping characters into spans, lines and blocks (spec 03 §6–7). The thresholds in
//! `tune.rs` were measured black-box against the reference.

use alloc::sync::Arc;

use super::model::{Block, BlockKind, Line, TextPage};
use super::tune::*;
use crate::font::Font;
use crate::geom::Point;
use crate::interp::{RawChar, RawPage};
use crate::options::{flags as F, ExtractOptions};

pub(super) struct Builder<'p> {
    pub page: TextPage,
    pub(super) fonts: &'p [Arc<Font>],
    pub(super) opts: ExtractOptions,
    /// Index of the first line of the open block, if any.
    pub(super) block_start: Option<u32>,
    pub(super) prev: Option<RawChar>,
    /// Origin of the open line's first character.
    line_start: Point,
}

pub(super) fn dot(a: Point, b: Point) -> f32 {
    a.x * b.x + a.y * b.y
}

fn cross(a: Point, b: Point) -> f32 {
    a.x * b.y - a.y * b.x
}

pub(super) fn sub(a: Point, b: Point) -> Point {
    Point {
        x: a.x - b.x,
        y: a.y - b.y,
    }
}

pub(super) fn pen(p: &RawChar) -> Point {
    Point {
        x: p.origin.x + p.dir.x * p.adv,
        y: p.origin.y + p.dir.y * p.adv,
    }
}

/// Scripts after which no gap space is inserted (measured: Latin, Greek, Cyrillic, Armenian
/// and general punctuation allow one; symbols, CJK, private use and the rest do not).
fn space_allowed_after(c: char) -> bool {
    let u = c as u32;
    u < 0x590 || (0x2000..0x20D0).contains(&u)
}

/// How a character relates to the open line.
enum Rel {
    /// Same line; `space` is 0 none, 1 normal, 2 large gap.
    Continue {
        space: u8,
    },
    NewLineSameBlock,
    NewLine,
}

impl<'p> Builder<'p> {
    pub fn new(raw: &'p RawPage, opts: ExtractOptions, width: f32, height: f32) -> Self {
        let page = TextPage {
            width,
            height,
            ..TextPage::default()
        };
        Self {
            page,
            fonts: &raw.fonts,
            opts,
            block_start: None,
            prev: None,
            line_start: Point::default(),
        }
    }

    fn relation(&self, rc: &RawChar) -> Rel {
        let Some(p) = &self.prev else {
            return Rel::NewLine;
        };
        if dot(p.dir, rc.dir) < DIR_SAME {
            return Rel::NewLine;
        }
        let small = p.size.min(rc.size).max(0.01);
        let size = rc.size.max(0.01);
        let perp = cross(p.dir, sub(rc.origin, p.origin));
        if perp.abs() >= BASELINE_TOL * small {
            return Rel::NewLine;
        }
        let along = dot(sub(rc.origin, pen(p)), p.dir);
        if along <= -LINE_GAP * size || along >= LINE_GAP * size {
            return Rel::NewLineSameBlock;
        }
        let allowed = !self.opts.has(F::TEXT_INHIBIT_SPACES)
            && p.c != ' '
            && rc.c != ' '
            && space_allowed_after(p.c);
        let space = match allowed {
            true if along > LARGE_SPACE_GAP * size + EPS => 2,
            true if along >= SPACE_GAP * size - EPS => 1,
            _ => 0,
        };
        Rel::Continue { space }
    }

    pub fn push(&mut self, rc: RawChar) {
        match self.relation(&rc) {
            Rel::Continue { space } => {
                if space > 0 {
                    self.synthetic_space(&rc, space == 2);
                }
            }
            Rel::NewLineSameBlock => {
                self.close_line();
                self.open_line(&rc);
            }
            Rel::NewLine => {
                self.close_line();
                if !self.same_block(&rc) {
                    self.close_block();
                }
                self.open_line(&rc);
            }
        }
        self.add_char(&rc, false);
        self.prev = Some(rc);
    }

    /// A new line on another baseline stays in the block when it starts no further along than
    /// the previous line and its baseline is within 1.5 em.
    fn same_block(&self, rc: &RawChar) -> bool {
        let (Some(_), Some(p)) = (self.block_start, &self.prev) else {
            return false;
        };
        if dot(p.dir, rc.dir) < DIR_SAME {
            return false;
        }
        let ahead = dot(sub(rc.origin, self.line_start), p.dir);
        let down = cross(p.dir, sub(rc.origin, p.origin));
        let small = p.size.min(rc.size).max(0.01);
        ahead <= BLOCK_INDENT_TOL && down.abs() <= BLOCK_GAP * small
    }

    pub(super) fn open_line(&mut self, rc: &RawChar) {
        if self.block_start.is_none() {
            self.block_start = Some(self.page.lines.len() as u32);
        }
        let s = self.page.spans.len() as u32;
        let wmode = self.fonts.get(rc.font as usize).map_or(0, |f| f.wmode);
        self.page.lines.push(Line {
            spans: s..s,
            wmode,
            dir: rc.dir,
            bbox: rc.bbox,
        });
        self.line_start = rc.origin;
    }

    fn close_line(&mut self) {
        let Some(line) = self.page.lines.last_mut() else {
            return;
        };
        let spans = &mut self.page.spans[line.spans.start as usize..line.spans.end as usize];
        if let Some(first) = spans.first() {
            line.bbox = spans
                .iter()
                .skip(1)
                .fold(first.bbox, |b, s| b.union(&s.bbox));
        }
        super::superscript::mark(spans, line.dir);
    }

    pub fn close_block(&mut self) {
        self.close_line();
        self.prev = None;
        let Some(start) = self.block_start.take() else {
            return;
        };
        let end = self.page.lines.len() as u32;
        if end == start {
            return;
        }
        let ls = &self.page.lines[start as usize..end as usize];
        let bbox = ls.iter().skip(1).fold(ls[0].bbox, |b, l| b.union(&l.bbox));
        let number = self.page.blocks.len() as u32;
        self.page.blocks.push(Block {
            number,
            bbox,
            kind: BlockKind::Text(start..end),
        });
    }

    pub fn image(&mut self, info: crate::stext::ImageInfo) {
        self.close_block();
        let number = self.page.blocks.len() as u32;
        self.page.blocks.push(Block {
            number,
            bbox: info.bbox,
            kind: BlockKind::Image(info),
        });
    }
}
