//! Test-only graphics helpers and runners.

use leafmark::geom::{Point, Rect};
use leafmark::markdown::{to_markdown, DocumentInput, Options, PageInput, Sequential};
use leafmark::stext::model::TextPage;
use leafmark::vector::{Drawing, Link, Segment};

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
    Drawing {
        bbox: r,
        fill: Some(color),
        stroke: None,
        fill_opacity: 1.0,
        stroke_opacity: 1.0,
        width: 0.0,
        closed: true,
        items: vec![Segment::Rect(r)],
    }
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
#[derive(Debug, Clone)]
pub struct PageData {
    pub text: TextPage,
    pub drawings: Vec<Drawing>,
    pub links: Vec<Link>,
    pub rotation: i32,
}

impl PageData {
    pub fn new(text: TextPage) -> Self {
        Self {
            text,
            drawings: Vec::new(),
            links: Vec::new(),
            rotation: 0,
        }
    }
}

/// Markdown of the given pages with options.
pub fn md_with(pages: &[PageData], o: &Options) -> String {
    let inputs: Vec<PageInput<'_>> = pages
        .iter()
        .enumerate()
        .map(|(i, p)| PageInput {
            number: i as u32,
            rotation: p.rotation,
            text: &p.text,
            drawings: &p.drawings,
            links: &p.links,
            images: &[],
        })
        .collect();
    to_markdown(
        &DocumentInput {
            pages: &inputs,
            toc: &[],
        },
        o,
        &Sequential,
    )
    .expect("to_markdown")
}

/// Markdown of one text page with default options.
pub fn md(page: TextPage) -> String {
    md_with(&[PageData::new(page)], &Options::default())
}
