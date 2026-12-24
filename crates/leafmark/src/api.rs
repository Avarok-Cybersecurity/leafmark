//! Entry points the language bindings need beyond [`crate::convert`]: the standalone header
//! classes (`IdentifyHeaders(doc, ...)`, `TocHeaders(doc)`) and span navigation for the
//! `hdr_info` callback. Everything here is built from the public core API, so the bindings stay
//! thin and no rule is restated outside the core.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::convert::ConvertError;
use crate::doc::Document;
use crate::exec::Executor;
use crate::geom::{Point, Rect};
use crate::markdown::{
    self, resolve_pages, HeaderSource, IdentifyHeaders, Options, PageSelection, SizeHistogram,
    SpanRef, TocHeaders,
};
use crate::options::{ExtractOptions, Mode};
use crate::stext::{BlockKind, Char, Span, TextPage};

/// `IdentifyHeaders(doc, pages=None, body_limit=12, max_levels=6)`: the document-wide font-size
/// scan over the selected pages (all pages for [`PageSelection::All`]), run on `exec`. The size
/// floor is the classic `fontsize_limit` default, the value `to_markdown` uses.
pub fn identify_headers<E: Executor>(
    doc: &Document,
    pages: &PageSelection,
    body_limit: f32,
    max_levels: u8,
    exec: &E,
) -> Result<IdentifyHeaders, ConvertError> {
    if !(1..=6).contains(&max_levels) {
        return Err(markdown::Error::InvalidOption(
            "max_levels must be an integer between 1 and 6",
        )
        .into());
    }
    let selected = resolve_pages(pages, u32::try_from(doc.page_count()).unwrap_or(u32::MAX))?;
    let floor = Options::default().fontsize_limit;
    let opts = ExtractOptions::for_mode(Mode::Dict);
    let hists = exec.map_pages(selected.len(), |k| {
        doc.extract_page(selected[k] as usize, &opts)
            .map(|p| SizeHistogram::from_page(&p.text, floor))
    });
    let mut merged = SizeHistogram::default();
    for h in hists {
        merged = merged.merge(&h?);
    }
    Ok(IdentifyHeaders::from_histogram(
        &merged, body_limit, max_levels,
    ))
}

/// The document outline as the Markdown layer reads it (`TocHeaders(doc)`, `toc_items`).
pub fn markdown_toc(doc: &Document) -> Result<Vec<markdown::TocEntry>, crate::Error> {
    Ok(doc
        .toc()?
        .into_iter()
        .map(|t| markdown::TocEntry {
            level: u8::try_from(t.level).unwrap_or(u8::MAX),
            title: t.title,
            page: i64::from(t.page),
        })
        .collect())
}

/// `TocHeaders.get_header_id(span, page)` for a span given only by its text: the level the
/// outline assigns to `text` on 0-based page `page` (0 = body).
pub fn toc_header_level(headers: &TocHeaders, page: u32, text: &str) -> u8 {
    let chars: Vec<Char> = text
        .chars()
        .map(|c| Char {
            c,
            origin: Point::default(),
            bbox: Rect::default(),
            synthetic: false,
        })
        .collect();
    let n = u32::try_from(chars.len()).unwrap_or(u32::MAX);
    let tp = TextPage {
        chars,
        spans: alloc::vec![Span {
            size: 0.0,
            flags: 0,
            char_flags: 0,
            bidi: 0,
            font: Arc::from(""),
            color: 0,
            alpha: 255,
            ascender: 0.0,
            descender: 0.0,
            origin: Point::default(),
            bbox: Rect::default(),
            chars: 0..n,
        }],
        ..TextPage::default()
    };
    headers.header_level(SpanRef {
        page: &tp,
        page_number: page,
        index: 0,
    })
}

/// Where a span sits: what `get_text("dict")` nesting and the `hdr_info` span carry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpanPlace {
    /// Block number (the block's position in the unsorted list).
    pub block: u32,
    /// Line number within the block.
    pub line: u32,
    /// Writing direction of the line.
    pub dir: Point,
}

/// Finds the block and line holding span `index` of `page`.
pub fn locate_span(page: &TextPage, index: u32) -> Option<SpanPlace> {
    let li = page
        .lines
        .partition_point(|l| l.spans.end <= index)
        .min(page.lines.len().checked_sub(1)?);
    let line = &page.lines[li];
    if !line.spans.contains(&index) {
        return None;
    }
    let li = u32::try_from(li).ok()?;
    page.blocks.iter().find_map(|b| match &b.kind {
        BlockKind::Text(r) if r.contains(&li) => Some(SpanPlace {
            block: b.number,
            line: li - r.start,
            dir: line.dir,
        }),
        _ => None,
    })
}

/// The span's text as extracted.
pub fn span_text(page: &TextPage, span: &Span) -> String {
    page.chars[span.chars.start as usize..span.chars.end as usize]
        .iter()
        .map(|c| c.c)
        .collect()
}
