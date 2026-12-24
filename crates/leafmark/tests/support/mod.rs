//! Test-only builders for hand-made pages (never used by production code).
#![allow(dead_code)]

use std::sync::Arc;

use leafmark::geom::{Point, Rect};
use leafmark::markdown::{to_markdown, DocumentInput, Options, PageInput, Sequential};
use leafmark::stext::model::{char_flags, font_flags, Block, BlockKind, Char, Line, Span, TextPage};
use leafmark::vector::{Drawing, Link, Segment};

/// Helvetica's reported ascender/descender (spec 03 §6.5); every test span uses them.
const ASC: f32 = 1.075;
const DESC: f32 = -0.299;
/// Advance per character, in em (a fixed pitch keeps geometry easy to reason about).
pub const ADV: f32 = 0.5;

/// One span to place.
#[derive(Clone, Debug)]
pub struct S {
    pub text: String,
    pub size: f32,
    pub flags: u32,
    pub char_flags: u32,
    pub color: u32,
    pub alpha: u8,
    pub rise: f32,
}

pub fn s(text: &str, size: f32) -> S {
    S { text: text.into(), size, flags: 0, char_flags: char_flags::FILLED, color: 0, alpha: 255, rise: 0.0 }
}

impl S {
    pub fn bold(mut self) -> Self {
        self.flags |= font_flags::BOLD;
        self
    }
    pub fn italic(mut self) -> Self {
        self.flags |= font_flags::ITALIC;
        self
    }
    pub fn mono(mut self) -> Self {
        self.flags |= font_flags::MONOSPACED;
        self
    }
    pub fn sup(mut self) -> Self {
        self.flags |= font_flags::SUPERSCRIPT;
        self.rise = 4.0;
        self
    }
    pub fn cflags(mut self, f: u32) -> Self {
        self.char_flags = f;
        self
    }
    pub fn color(mut self, c: u32) -> Self {
        self.color = c;
        self
    }
    pub fn alpha(mut self, a: u8) -> Self {
        self.alpha = a;
        self
    }
}

/// Builds a [`TextPage`] block by block, line by line.
pub struct PageBuilder {
    page: TextPage,
    block_lines: Option<u32>,
    dir: Point,
}

impl PageBuilder {
    pub fn new(w: f32, h: f32) -> Self {
        let page = TextPage { width: w, height: h, ..TextPage::default() };
        Self { page, block_lines: None, dir: Point { x: 1.0, y: 0.0 } }
    }

    /// Lines added from now on run in this direction (unrotated frame).
    pub fn dir(&mut self, x: f32, y: f32) -> &mut Self {
        self.dir = Point { x, y };
        self
    }

    /// Close the current block; the next line starts a new one.
    pub fn block(&mut self) -> &mut Self {
        if let Some(first) = self.block_lines.take() {
            let end = self.page.lines.len() as u32;
            let bbox = self.page.lines[first as usize..].iter().fold(self.page.lines[first as usize].bbox, |b, l| b.union(&l.bbox));
            let number = self.page.blocks.len() as u32;
            self.page.blocks.push(Block { number, bbox, kind: BlockKind::Text(first..end) });
        }
        self
    }

    /// A line whose spans follow each other from `x` on the baseline `y`.
    pub fn line(&mut self, x: f32, y: f32, spans: &[S]) -> &mut Self {
        if self.block_lines.is_none() {
            self.block_lines = Some(self.page.lines.len() as u32);
        }
        let first_span = self.page.spans.len() as u32;
        let mut cx = x;
        for sp in spans {
            let base = y - sp.rise;
            let start = self.page.chars.len() as u32;
            for c in sp.text.chars() {
                let adv = ADV * sp.size;
                let bbox = Rect::new(cx, base - ASC * sp.size, cx + adv, base - DESC * sp.size);
                self.page.chars.push(Char { c, origin: Point { x: cx, y: base }, bbox, synthetic: false });
                cx += adv;
            }
            let end = self.page.chars.len() as u32;
            let x0 = self.page.chars.get(start as usize).map_or(cx, |c| c.bbox.x0);
            self.page.spans.push(Span {
                size: sp.size,
                flags: sp.flags,
                char_flags: sp.char_flags,
                bidi: 0,
                font: Arc::from("Helvetica"),
                color: sp.color,
                alpha: sp.alpha,
                ascender: ASC,
                descender: DESC,
                origin: Point { x: x0, y: base },
                bbox: Rect::new(x0, base - ASC * sp.size, cx, base - DESC * sp.size),
                chars: start..end,
            });
        }
        let end_span = self.page.spans.len() as u32;
        let bbox = self.page.spans[first_span as usize..].iter().fold(self.page.spans[first_span as usize].bbox, |b, s| b.union(&s.bbox));
        self.page.lines.push(Line { spans: first_span..end_span, wmode: 0, dir: self.dir, bbox });
        self
    }

    /// One-span convenience line.
    pub fn text(&mut self, x: f32, y: f32, text: &str, size: f32) -> &mut Self {
        self.line(x, y, &[s(text, size)])
    }

    pub fn finish(&mut self) -> TextPage {
        self.block();
        std::mem::take(&mut self.page)
    }
}

/// A stroked straight line.
pub fn stroke_line(x0: f32, y0: f32, x1: f32, y1: f32) -> Drawing {
    let seg = Segment::Line(Point { x: x0, y: y0 }, Point { x: x1, y: y1 });
    Drawing {
        bbox: Rect::new(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)),
        fill: None,
        stroke: Some(0),
        fill_opacity: 1.0,
        stroke_opacity: 1.0,
        width: 1.0,
        closed: false,
        items: vec![seg],
    }
}

/// A filled rectangle (no stroke).
pub fn fill_rect(r: Rect, color: u32) -> Drawing {
    Drawing { bbox: r, fill: Some(color), stroke: None, fill_opacity: 1.0, stroke_opacity: 1.0, width: 0.0, closed: true, items: vec![Segment::Rect(r)] }
}

/// Grid rules: horizontal lines at `ys` over `[xs0, xsN]`, vertical lines at `xs`.
pub fn grid(xs: &[f32], ys: &[f32]) -> Vec<Drawing> {
    let (x0, x1) = (xs[0], xs[xs.len() - 1]);
    let (y0, y1) = (ys[0], ys[ys.len() - 1]);
    let mut d: Vec<Drawing> = ys.iter().map(|&y| stroke_line(x0, y, x1, y)).collect();
    d.extend(xs.iter().map(|&x| stroke_line(x, y0, x, y1)));
    d
}

/// A full page input with optional graphics.
pub struct PageData {
    pub text: TextPage,
    pub drawings: Vec<Drawing>,
    pub links: Vec<Link>,
    pub rotation: i32,
}

impl PageData {
    pub fn new(text: TextPage) -> Self {
        Self { text, drawings: Vec::new(), links: Vec::new(), rotation: 0 }
    }
}

/// Markdown of the given pages with options.
pub fn md_with(pages: &[PageData], o: &Options) -> String {
    let inputs: Vec<PageInput<'_>> = pages
        .iter()
        .enumerate()
        .map(|(i, p)| PageInput { number: i as u32, rotation: p.rotation, text: &p.text, drawings: &p.drawings, links: &p.links, images: &[] })
        .collect();
    to_markdown(&DocumentInput { pages: &inputs, toc: &[] }, o, &Sequential).expect("to_markdown")
}

/// Markdown of one text page with default options.
pub fn md(page: TextPage) -> String {
    md_with(&[PageData::new(page)], &Options::default())
}
