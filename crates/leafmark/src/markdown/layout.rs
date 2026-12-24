//! The page before emission: visible spans, styles, tables and column boxes.

use alloc::vec::Vec;

use super::columns::column_boxes;
use super::frame::Frame;
use super::graphics::{background_color, image_areas};
use super::lines::LineSource;
use super::options::{Options, TableStrategy};
use super::page::PageInput;
use super::style::{decoration_rules, span_styles, SpanStyle};
use super::visibility::{alpha_visible, dedupe_fake_bold, keep_mask, VisibilityRules};
use crate::geom::Rect;
use crate::tables::{find_tables, Table, TableSettings};
use crate::vector::Drawing;

/// What emission needs from the layout pass.
pub(super) struct Layout<'a> {
    pub frame: Frame,
    pub unrotated: Rect,
    /// The drawings taking part (none when vectors are disabled).
    pub all: &'a [Drawing],
    /// The page background colour, when detected.
    pub bg: Option<u32>,
    pub tables: Vec<Table>,
    pub styles: Vec<SpanStyle>,
    pub src: LineSource,
    /// Column boxes in creation order.
    pub boxes: Vec<Rect>,
}

impl Layout<'_> {
    /// A drawing filled with the background colour and not stroked.
    pub fn in_bg(&self, d: &Drawing) -> bool {
        self.bg.is_some() && d.fill == self.bg && d.stroke.is_none()
    }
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

/// Run the layout pass with resolved options.
pub(super) fn layout<'a>(p: &PageInput<'a>, o: &Options) -> Layout<'a> {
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
    Layout {
        frame,
        unrotated,
        all,
        bg,
        tables,
        styles,
        src,
        boxes,
    }
}

/// The column boxes of a page, as the Markdown pass reads it (the counterpart of
/// pymupdf4llm's public `column_boxes` helper), in creation order.
pub fn page_column_boxes(p: &PageInput<'_>, o: &Options) -> Vec<Rect> {
    layout(p, o).boxes
}
