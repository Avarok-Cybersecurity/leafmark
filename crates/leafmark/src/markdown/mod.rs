//! pymupdf4llm's classic `to_markdown` (spec 01, 02 Part A) over the structured-text page model.
//!
//! The document pass is a reduction (per-page font-size histograms merged into one header
//! table), then every selected page renders independently on the [`Executor`], then the pages
//! are joined in selection order.

mod blank_lines;
pub(crate) mod chars;
mod chunks;
mod classify;
mod columns;
mod emit;
mod error;
mod frame;
mod graphics;
mod headers;
mod inline;
mod layout;
mod line_source;
mod lines;
mod normalize;
mod option_kinds;
mod options;
mod page;
mod pages;
mod presentation;
mod style;
mod visibility;
mod writer;

#[cfg(feature = "parallel")]
pub use crate::exec::Rayon;
pub use crate::exec::{Executor, Sequential};
pub use chunks::{page_separator, PageChunk, TableInfo, Word};
pub use error::Error;
pub use headers::{
    prefix, HeaderSource, IdentifyHeaders, NoHeaders, SizeHistogram, SpanRef, TocEntry, TocHeaders,
};
pub use layout::page_column_boxes;
pub use options::{HdrInfo, Margins, Options, PageSelection, TableOutput, TableStrategy};
pub use page::{render_page, PageInput, PageOutput};
pub use pages::resolve_pages;

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

/// The whole document as the Markdown pass sees it: every page in document order (the header
/// scan reads all of them even when `pages` selects a subset, A1.1) and the outline.
#[derive(Debug, Clone, Copy)]
pub struct DocumentInput<'a> {
    /// Every page, index = 0-based page number.
    pub pages: &'a [PageInput<'a>],
    /// `get_toc()` entries.
    pub toc: &'a [TocEntry],
}

/// Build the header source for `hdr_info` (the document-wide scan runs on the executor).
pub fn header_source<E: Executor>(
    doc: &DocumentInput<'_>,
    o: &Options,
    exec: &E,
) -> Arc<dyn HeaderSource + Send + Sync> {
    match &o.hdr_info {
        HdrInfo::Identify {
            body_limit,
            max_levels,
        } => {
            let hists = exec.map_pages(doc.pages.len(), |i| {
                SizeHistogram::from_page(doc.pages[i].text, o.fontsize_limit)
            });
            let merged = hists
                .iter()
                .fold(SizeHistogram::default(), |acc, h| acc.merge(h));
            Arc::new(IdentifyHeaders::from_histogram(
                &merged,
                *body_limit,
                *max_levels,
            ))
        }
        HdrInfo::Disabled => Arc::new(NoHeaders),
        HdrInfo::Toc => Arc::new(TocHeaders::new(doc.toc)),
        HdrInfo::Custom(h) => Arc::clone(h),
    }
}

fn render_selected<E: Executor>(
    doc: &DocumentInput<'_>,
    o: &Options,
    exec: &E,
) -> Result<(Vec<u32>, Vec<PageOutput>), Error> {
    let o = o.resolve()?;
    let selected = resolve_pages(&o.pages, doc.pages.len() as u32)?;
    let headers = header_source(doc, &o, exec);
    let h: &(dyn HeaderSource + Sync) = &*headers;
    let outs = exec.map_pages(selected.len(), |k| {
        render_page(&doc.pages[selected[k] as usize], h, &o)
    });
    Ok((selected, outs))
}

/// `to_markdown(..., page_chunks=False)`: all selected pages joined, with separators when
/// `page_separators` is set.
pub fn to_markdown<E: Executor>(
    doc: &DocumentInput<'_>,
    o: &Options,
    exec: &E,
) -> Result<String, Error> {
    let (selected, outs) = render_selected(doc, o, exec)?;
    let mut s = String::with_capacity(outs.iter().map(|p| p.text.len() + 32).sum());
    for (pno, out) in selected.iter().zip(&outs) {
        s.push_str(&out.text);
        if o.page_separators {
            page_separator(*pno, &mut s);
        }
    }
    Ok(s)
}

/// `to_markdown(..., page_chunks=True)` (also forced by `extract_words`).
pub fn to_page_chunks<E: Executor>(
    doc: &DocumentInput<'_>,
    o: &Options,
    exec: &E,
) -> Result<Vec<PageChunk>, Error> {
    let (selected, outs) = render_selected(doc, o, exec)?;
    Ok(selected
        .iter()
        .zip(outs)
        .map(|(&pno, out)| {
            let mut text = out.text;
            if o.page_separators {
                page_separator(pno, &mut text);
            }
            PageChunk {
                page: pno + 1,
                toc_items: doc
                    .toc
                    .iter()
                    .filter(|e| i64::from(e.page) == i64::from(pno) + 1)
                    .cloned()
                    .collect(),
                tables: out.tables,
                images: doc.pages[pno as usize].images.to_vec(),
                graphics: out.graphics,
                text,
                words: out.words,
            }
        })
        .collect())
}
