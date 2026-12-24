//! One page to Markdown. Pure: reads the page model, returns strings and records.

use alloc::string::String;
use alloc::vec::Vec;

use super::chunks::{words, TableInfo, Word};
use super::classify::Classifier;
use super::columns::{reading_order, Item, ItemKind};
use super::emit::Emitter;
use super::graphics::graphics_clusters;
use super::headers::HeaderSource;
use super::inline::InlineCtx;
use super::layout::layout;
use super::lines::{box_lines, PageLines, Scratch};
use super::options::Options;
use crate::geom::Rect;
use crate::stext::model::{ImageInfo, TextPage};
use crate::vector::{Drawing, Link};

/// Everything the Markdown pass needs from one page.
#[derive(Debug, Clone, Copy)]
pub struct PageInput<'a> {
    /// 0-based page number.
    pub number: u32,
    /// `/Rotate` in degrees (multiples of 90).
    pub rotation: i32,
    /// Structured text (its `width`/`height` are the unrotated CropBox size).
    pub text: &'a TextPage,
    /// Vector graphics.
    pub drawings: &'a [Drawing],
    /// Link annotations.
    pub links: &'a [Link],
    /// Image placements (`get_image_info`).
    pub images: &'a [ImageInfo],
}

/// The Markdown of one page plus the records `page_chunks` reports.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PageOutput {
    /// The page's Markdown.
    pub text: String,
    /// Detected tables.
    pub tables: Vec<TableInfo>,
    /// Clusters of vector graphics large enough to be pictures.
    pub graphics: Vec<Rect>,
    /// Words in output order (only with `extract_words`).
    pub words: Vec<Word>,
}

/// Render one page with resolved options ([`Options::resolve`]).
pub fn render_page(
    p: &PageInput<'_>,
    headers: &(dyn HeaderSource + Sync),
    o: &Options,
) -> PageOutput {
    let page = p.text;
    let lay = layout(p, o);
    let (frame, tables, styles, boxes) = (lay.frame, &lay.tables, &lay.styles, &lay.boxes);
    let mut lines = PageLines::default();
    let mut scratch = Scratch::default();
    let box_ranges: Vec<_> = boxes
        .iter()
        .map(|b| box_lines(page, &lay.src, b, &mut lines, &mut scratch))
        .collect();
    let mut items: Vec<Item> = boxes
        .iter()
        .enumerate()
        .map(|(i, b)| Item {
            bbox: *b,
            kind: ItemKind::Column(i as u32),
        })
        .collect();
    items.extend(tables.iter().enumerate().map(|(i, t)| Item {
        bbox: frame.rect(&t.grid.bbox),
        kind: ItemKind::Table(i as u32),
    }));
    reading_order(&mut items);
    let inline = InlineCtx {
        page,
        styles,
        links: p.links,
        use_glyphs: o.use_glyphs,
    };
    let classify = Classifier {
        page,
        page_number: p.number,
        styles,
        headers,
        ignore_code: o.ignore_code,
    };
    let emitter = Emitter {
        inline,
        classify,
        lines: &lines,
        boxes: &box_ranges,
        tables,
        table_output: o.table_output,
    };
    let mut text = String::with_capacity(page.chars.len() + page.lines.len() * 4);
    let emitted = emitter.emit(&items, &mut text);

    let skip = |i: usize| {
        let d = &lay.all[i];
        lay.in_bg(d)
            || tables
                .iter()
                .any(|t| !d.bbox.intersect(&t.grid.bbox).is_empty())
    };
    PageOutput {
        text,
        tables: tables
            .iter()
            .map(|t| TableInfo {
                bbox: t.grid.bbox,
                rows: t.grid.row_count(),
                columns: t.grid.col_count(),
            })
            .collect(),
        graphics: graphics_clusters(lay.all, &lay.unrotated, o.image_size_limit, &skip),
        words: if o.extract_words {
            words(page, &lines, &emitted)
        } else {
            Vec::new()
        },
    }
}
