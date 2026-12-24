//! Whole-document conversions: extraction of every page on the executor, then the Markdown layer.
//! The header scan reads every page even when `pages` selects a subset (spec 02 A1), so every
//! page is extracted; extraction and rendering both run per page on the caller's executor.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::doc::{Document, PageContent};
use crate::exec::Executor;
use crate::markdown::{self, DocumentInput, Options, PageChunk, PageInput};
use crate::options::{ExtractOptions, Mode};
use crate::stext::{BlockKind, ImageInfo};

/// Why a conversion failed.
#[derive(Debug, Clone, PartialEq)]
pub enum ConvertError {
    /// Opening or extracting failed.
    Document(crate::Error),
    /// The Markdown layer refused the options or the page selection.
    Markdown(markdown::Error),
}

impl fmt::Display for ConvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document(e) => e.fmt(f),
            Self::Markdown(e) => e.fmt(f),
        }
    }
}

impl From<crate::Error> for ConvertError {
    fn from(e: crate::Error) -> Self {
        Self::Document(e)
    }
}

impl From<markdown::Error> for ConvertError {
    fn from(e: markdown::Error) -> Self {
        Self::Markdown(e)
    }
}

/// One extracted page with what the Markdown layer needs beside the text.
struct Extracted {
    rotation: i32,
    content: PageContent,
    images: Vec<ImageInfo>,
}

/// Extraction per page on the executor. Without `std` the parser's document is not `Sync`,
/// so pages are extracted one after another there.
#[cfg(feature = "std")]
fn map_doc_pages<T: Send, E: Executor>(
    doc: &Document,
    exec: &E,
    f: impl Fn(usize) -> T + Sync + Send,
) -> Vec<T> {
    exec.map_pages(doc.page_count(), f)
}

#[cfg(not(feature = "std"))]
fn map_doc_pages<T: Send, E: Executor>(
    doc: &Document,
    _exec: &E,
    f: impl Fn(usize) -> T,
) -> Vec<T> {
    (0..doc.page_count()).map(f).collect()
}

fn extract_all<E: Executor>(doc: &Document, exec: &E) -> Result<Vec<Extracted>, ConvertError> {
    let opts = ExtractOptions {
        drawings: true,
        links: true,
        ..ExtractOptions::for_mode(Mode::Dict)
    };
    let pages = map_doc_pages(doc, exec, |i| -> Result<Extracted, crate::Error> {
        let rotation = i32::from(doc.page_geom(i)?.rotation);
        let content = doc.extract_page(i, &opts)?;
        let images = content
            .text
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKind::Image(info) => Some(info.clone()),
                BlockKind::Text(_) => None,
            })
            .collect();
        Ok(Extracted {
            rotation,
            content,
            images,
        })
    });
    pages
        .into_iter()
        .map(|p| p.map_err(ConvertError::from))
        .collect()
}

fn with_input<T>(
    doc: &Document,
    pages: &[Extracted],
    f: impl FnOnce(&DocumentInput<'_>) -> Result<T, markdown::Error>,
) -> Result<T, ConvertError> {
    let toc: Vec<markdown::TocEntry> = doc
        .toc()?
        .into_iter()
        .map(|t| markdown::TocEntry {
            level: u8::try_from(t.level).unwrap_or(u8::MAX),
            title: t.title,
            page: i64::from(t.page),
        })
        .collect();
    let inputs: Vec<PageInput<'_>> = pages
        .iter()
        .enumerate()
        .map(|(i, p)| PageInput {
            number: u32::try_from(i).unwrap_or(u32::MAX),
            rotation: p.rotation,
            text: &p.content.text,
            drawings: &p.content.drawings,
            links: &p.content.links,
            images: &p.images,
        })
        .collect();
    Ok(f(&DocumentInput {
        pages: &inputs,
        toc: &toc,
    })?)
}

/// pymupdf4llm's `to_markdown(doc, ...)` (classic engine) as one string.
pub fn to_markdown<E: Executor>(
    doc: &Document,
    o: &Options,
    exec: &E,
) -> Result<String, ConvertError> {
    let pages = extract_all(doc, exec)?;
    with_input(doc, &pages, |input| markdown::to_markdown(input, o, exec))
}

/// `to_markdown(doc, page_chunks=True, ...)`: one chunk per selected page.
pub fn to_page_chunks<E: Executor>(
    doc: &Document,
    o: &Options,
    exec: &E,
) -> Result<Vec<PageChunk>, ConvertError> {
    let pages = extract_all(doc, exec)?;
    with_input(doc, &pages, |input| {
        markdown::to_page_chunks(input, o, exec)
    })
}
