//! Per-page extraction: interpret, group, collect links. Independent per page.

use alloc::string::String;
use alloc::vec::Vec;

use hayro_syntax::object::{Array, Stream};

use super::dest::PageIndex;
use super::page::PageGeom;
use super::Document;
use crate::error::Error;
use crate::exec::Executor;
use crate::geom::Rect;
use crate::interp::{run_annotations, Interp};
use crate::options::ExtractOptions;
use crate::stext::{self, TextPage};
use crate::vector::{Drawing, Link};

/// Everything extracted from one page.
#[derive(Debug, Clone, PartialEq)]
pub struct PageContent {
    /// Structured text.
    pub text: TextPage,
    /// Vector paths (when `ExtractOptions::drawings`).
    pub drawings: Vec<Drawing>,
    /// Links (when `ExtractOptions::links`).
    pub links: Vec<Link>,
    /// Malformed input that was skipped.
    pub warnings: Vec<String>,
}

impl Document {
    /// Extracts the pages `indices` (0-based, any order, repeats allowed) on `exec`; one result
    /// per index, in the same order, so a bad page fails alone.
    pub fn extract_pages<E: Executor>(
        &self,
        indices: &[usize],
        opts: &ExtractOptions,
        exec: &E,
    ) -> Vec<Result<PageContent, Error>> {
        exec.map_pages(indices.len(), |k| self.extract_page(indices[k], opts))
    }

    /// Extracts page `index` (0-based).
    pub fn extract_page(&self, index: usize, opts: &ExtractOptions) -> Result<PageContent, Error> {
        let pdf = self.pdf()?;
        let pages = pdf.pages();
        let page = pages.get(index).ok_or(Error::PageOutOfRange {
            index,
            count: pages.len(),
        })?;
        let geom = PageGeom::of(page);
        let page_box = Rect::new(0.0, 0.0, geom.width, geom.height);
        let mut it = Interp::new(&self.fonts, *opts, geom.to_page, page_box);
        let raw = page.raw();
        if !opts.has(crate::options::flags::TEXT_IGNORE_ACTUALTEXT) {
            it.set_mcid_text(super::structure::mcid_actual_text(
                pdf,
                &self.parent_tree,
                raw,
            ));
        }
        let mut content = Vec::new();
        if let Some(s) = raw.get::<Stream<'_>>(b"Contents") {
            content = s.decoded().map(|c| c.into_owned()).unwrap_or_default();
        } else if let Some(a) = raw.get::<Array<'_>>(b"Contents") {
            for s in a.iter::<Stream<'_>>() {
                if let Ok(c) = s.decoded() {
                    content.extend_from_slice(&c);
                    content.push(b'\n');
                }
            }
        }
        it.run(&content, page.resources());
        run_annotations(&mut it, raw, page.resources(), geom.to_page);
        let raw_page = it.finish();
        let text = stext::build(&raw_page, *opts, geom.width, geom.height);
        let links = if opts.links {
            super::links::collect(pdf, page, &geom, &PageIndex::new(pdf))
        } else {
            Vec::new()
        };
        Ok(PageContent {
            text,
            drawings: raw_page.drawings,
            links,
            warnings: raw_page.warnings,
        })
    }
}
