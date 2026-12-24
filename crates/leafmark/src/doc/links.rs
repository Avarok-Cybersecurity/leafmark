//! Link annotations (`get_links()`, spec 03 §8): URI and GoTo targets.

use alloc::string::String;
use alloc::vec::Vec;

use hayro_syntax::object::{Array, Dict, Name, Object};
use hayro_syntax::page::Page;
use hayro_syntax::Pdf;

use super::dest::{resolve, PageIndex};
use super::page::PageGeom;
use crate::geom::Rect;
use crate::vector::Link;

/// The page's `/Link` annotations in page space.
pub fn collect(pdf: &Pdf, page: &Page<'_>, geom: &PageGeom, pages: &PageIndex) -> Vec<Link> {
    let mut out = Vec::new();
    let Some(annots) = page.raw().get::<Array<'_>>(b"Annots") else {
        return out;
    };
    for a in annots.iter::<Dict<'_>>() {
        if a.get::<Name<'_>>(b"Subtype").as_deref() != Some(b"Link") {
            continue;
        }
        let Some(r) = a.get::<hayro_syntax::object::Rect>(b"Rect") else {
            continue;
        };
        let p0 = geom
            .to_page
            .apply(r.x0.min(r.x1) as f32, r.y0.max(r.y1) as f32);
        let p1 = geom
            .to_page
            .apply(r.x0.max(r.x1) as f32, r.y0.min(r.y1) as f32);
        let from = Rect::new(p0.x, p0.y, p1.x, p1.y);
        let mut link = Link {
            from,
            uri: None,
            page: None,
        };
        let action = a.get::<Dict<'_>>(b"A");
        match action
            .as_ref()
            .and_then(|d| d.get::<Name<'_>>(b"S"))
            .as_deref()
        {
            Some(b"URI") => {
                link.uri = action
                    .as_ref()
                    .and_then(|d| d.get::<hayro_syntax::object::String<'_>>(b"URI"))
                    .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned());
            }
            Some(b"GoTo") => {
                let d = action.as_ref().and_then(|d| d.get::<Object<'_>>(b"D"));
                link.page = d.and_then(|d| resolve(pdf, d, pages)).map(|d| d.page);
            }
            _ => {
                link.page = a
                    .get::<Object<'_>>(b"Dest")
                    .and_then(|d| resolve(pdf, d, pages))
                    .map(|d| d.page);
            }
        }
        if link.uri.is_some() || link.page.is_some() {
            out.push(link);
        }
    }
    out
}
