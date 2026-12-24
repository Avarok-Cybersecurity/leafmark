//! One page to Markdown. Pure: reads the page model, returns strings and records.

use alloc::string::String;
use alloc::vec::Vec;

use super::chunks::{words, TableInfo, Word};
use super::classify::Classifier;
use super::columns::{column_boxes, reading_order, Item, ItemKind};
use super::emit::Emitter;
use super::frame::Frame;
use super::graphics::{background_color, graphics_clusters, image_areas};
use super::headers::HeaderSource;
use super::inline::InlineCtx;
use super::lines::{box_lines, LineSource, PageLines, Scratch};
use super::options::{Options, TableStrategy};
use super::style::{decoration_rules, span_styles};
use super::visibility::{alpha_visible, dedupe_fake_bold, keep_mask, VisibilityRules};
use crate::geom::Rect;
use crate::stext::model::{ImageInfo, TextPage};
use crate::tables::{find_tables, Table, TableSettings};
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

fn find_page_tables(
    p: &PageInput<'_>,
    o: &Options,
    drawings: &[&Drawing],
    bg: Option<u32>,
) -> Vec<Table> {
    let strict = match o.table_strategy {
        TableStrategy::Disabled => return Vec::new(),
        TableStrategy::LinesStrict => true,
        TableStrategy::Lines => false,
    };
    let page = p.text;
    let keep = |i: u32| {
        let s = &page.spans[i as usize];
        alpha_visible(s.alpha, s.char_flags, o.ignore_alpha) && bg != Some(s.color)
    };
    find_tables(
        page,
        drawings.iter().copied(),
        &TableSettings::new(strict),
        &keep,
        o.use_glyphs,
    )
}

/// Render one page with resolved options ([`Options::resolve`]).
pub fn render_page(
    p: &PageInput<'_>,
    headers: &(dyn HeaderSource + Sync),
    o: &Options,
) -> PageOutput {
    let page = p.text;
    let frame = Frame::new(page.width, page.height, p.rotation);
    let unrotated = Rect::new(0.0, 0.0, page.width, page.height);
    let all: &[Drawing] = if o.vectors_enabled(p.drawings.len()) {
        p.drawings
    } else {
        &[]
    };
    let bg = if o.detect_bg_color {
        background_color(all, &unrotated)
    } else {
        None
    };
    let in_bg = |d: &Drawing| bg.is_some() && d.fill == bg && d.stroke.is_none();
    let drawings: Vec<&Drawing> = all.iter().filter(|d| !in_bg(d)).collect();

    let tables = find_page_tables(p, o, &drawings, bg);
    let mut exclusions: Vec<Rect> = tables.iter().map(|t| t.grid.bbox).collect();
    exclusions.extend(tables.iter().filter_map(|t| t.header.bbox));
    if !o.ignore_images {
        exclusions.extend(image_areas(p.images, &unrotated, o.image_size_limit));
    }
    let pr = frame.page_rect();
    let m = o.margins;
    let clip = Rect::new(
        pr.x0 + m.left,
        pr.y0 + m.top,
        pr.x1 - m.right,
        pr.y1 - m.bottom,
    );
    let rules = VisibilityRules {
        frame,
        clip,
        background: bg,
        ignore_alpha: o.ignore_alpha,
        exclusions: &exclusions,
    };
    let mut keep = keep_mask(page, &rules);
    let fake_bold = dedupe_fake_bold(page, &mut keep);
    let hrules = decoration_rules(drawings.iter().copied());
    let styles = span_styles(page, &fake_bold, &hrules, p.links);
    let src = LineSource::new(page, &frame, &keep);
    let block_boxes: Vec<Rect> = src.block_boxes().into_iter().map(|(_, r)| r).collect();
    let table_boxes: Vec<Rect> = tables.iter().map(|t| frame.rect(&t.grid.bbox)).collect();
    let boxes = column_boxes(&block_boxes, &table_boxes);
    let mut lines = PageLines::default();
    let mut scratch = Scratch::default();
    let box_ranges: Vec<_> = boxes
        .iter()
        .map(|b| box_lines(page, &src, b, &mut lines, &mut scratch))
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
        styles: &styles,
        links: p.links,
        use_glyphs: o.use_glyphs,
    };
    let classify = Classifier {
        page,
        page_number: p.number,
        styles: &styles,
        headers,
        ignore_code: o.ignore_code,
    };
    let emitter = Emitter {
        inline,
        classify,
        lines: &lines,
        boxes: &box_ranges,
        tables: &tables,
        table_output: o.table_output,
    };
    let mut text = String::with_capacity(page.chars.len() + page.lines.len() * 4);
    let emitted = emitter.emit(&items, &mut text);

    let skip = |i: usize| {
        let d = &all[i];
        in_bg(d)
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
        graphics: graphics_clusters(all, &unrotated, o.image_size_limit, &skip),
        words: if o.extract_words {
            words(page, &lines, &emitted)
        } else {
            Vec::new()
        },
    }
}
