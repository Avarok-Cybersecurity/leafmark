//! Grouping characters into spans, lines and blocks (spec 03 §6–7).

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

/// How a character relates to the open line.
enum Rel {
    Continue { space: bool },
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
        }
    }

    fn relation(&self, rc: &RawChar) -> Rel {
        let Some(p) = &self.prev else {
            return Rel::NewLine;
        };
        if dot(p.dir, rc.dir) < DIR_SAME {
            return Rel::NewLine;
        }
        let end = Point {
            x: p.origin.x + p.dir.x * p.adv,
            y: p.origin.y + p.dir.y * p.adv,
        };
        let d = sub(rc.origin, end);
        let along = dot(d, p.dir);
        let perp = cross(p.dir, d);
        let size = p.size.max(rc.size).max(0.01);
        if perp.abs() > BASELINE_TOL * size {
            return Rel::NewLine;
        }
        if along < -BACKWARD_TOL * size || along >= LINE_GAP * size {
            return Rel::NewLineSameBlock;
        }
        let space = along >= SPACE_GAP * p.size.max(0.01)
            && !self.opts.has(F::TEXT_INHIBIT_SPACES)
            && !p.c.is_whitespace()
            && !rc.c.is_whitespace();
        Rel::Continue { space }
    }

    pub fn push(&mut self, rc: RawChar) {
        match self.relation(&rc) {
            Rel::Continue { space } => {
                if space {
                    self.synthetic_space(&rc);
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

    /// Whether a character starting a new line on a different baseline stays in the block.
    fn same_block(&self, rc: &RawChar) -> bool {
        let Some(start) = self.block_start else {
            return false;
        };
        let Some(last) = self
            .page
            .lines
            .last()
            .filter(|_| self.page.lines.len() as u32 > start)
        else {
            return false;
        };
        let first_span = &self.page.spans[last.spans.start as usize];
        if dot(last.dir, rc.dir) < DIR_SAME {
            return false;
        }
        let down = cross(last.dir, sub(rc.origin, first_span.origin));
        let size = first_span.size.max(rc.size).max(0.01);
        down > 0.0 && down <= BLOCK_GAP * size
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
