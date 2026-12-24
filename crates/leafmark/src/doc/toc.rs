//! `get_toc()` (spec 03 §4, 07 §9): a depth-first walk of the outline tree.

use alloc::string::String;
use alloc::vec::Vec;

use hayro_syntax::object::{Dict, Name, Object, ObjectIdentifier};

use super::dest::{resolve, PageIndex};
use super::Document;
use crate::error::Error;
use crate::text_string::decode_text_string;

/// Destination details (`simple=False`).
#[derive(Debug, Clone, PartialEq)]
pub struct TocDest {
    /// 1 `LINK_GOTO`, 4 `LINK_NAMED`, 0 none.
    pub kind: u8,
    /// Object number of the outline item.
    pub xref: u32,
    /// 0-based page, -1 when unresolved.
    pub page: i32,
    /// `/XYZ` left/top in PDF user space.
    pub to: Option<(f32, f32)>,
    /// Zoom.
    pub zoom: f32,
    /// Named destination.
    pub named: Option<String>,
}

/// One outline entry.
#[derive(Debug, Clone, PartialEq)]
pub struct TocEntry {
    /// 1-based depth.
    pub level: u32,
    /// Title.
    pub title: String,
    /// 1-based page, -1 when none.
    pub page: i32,
    /// Details.
    pub dest: TocDest,
}

const MAX_ITEMS: usize = 100_000;

impl Document {
    /// The outline; `Error::Encrypted` while locked.
    pub fn toc(&self) -> Result<Vec<TocEntry>, Error> {
        let pdf = self.pdf()?;
        let mut out = Vec::new();
        let Some(cat) = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id()) else {
            return Ok(out);
        };
        let Some(first) = cat
            .get::<Dict<'_>>(b"Outlines")
            .and_then(|o| o.get::<Dict<'_>>(b"First"))
        else {
            return Ok(out);
        };
        let pages = PageIndex::new(pdf);
        let mut seen: Vec<ObjectIdentifier> = Vec::new();
        let mut stack: Vec<(Dict<'_>, u32)> = alloc::vec![(first, 1)];
        while let Some((item, level)) = stack.pop() {
            if out.len() >= MAX_ITEMS {
                break;
            }
            if let Some(id) = item.obj_id() {
                if seen.contains(&id) {
                    continue;
                }
                seen.push(id);
            }
            let title = item
                .get::<hayro_syntax::object::String<'_>>(b"Title")
                .map(|s| decode_text_string(s.as_bytes()))
                .unwrap_or_default();
            let target = item.get::<Object<'_>>(b"Dest").or_else(|| {
                let a = item.get::<Dict<'_>>(b"A")?;
                (a.get::<Name<'_>>(b"S").as_deref() == Some(b"GoTo"))
                    .then(|| a.get::<Object<'_>>(b"D"))
                    .flatten()
            });
            let named = match &target {
                Some(Object::Name(n)) => Some(String::from(n.as_str())),
                Some(Object::String(s)) => Some(decode_text_string(s.as_bytes())),
                _ => None,
            };
            let d = target.and_then(|t| resolve(pdf, t, &pages));
            let dest = TocDest {
                kind: if d.is_none() {
                    0
                } else if named.is_some() {
                    4
                } else {
                    1
                },
                xref: item.obj_id().map_or(0, |o| o.obj_number.max(0) as u32),
                page: d.map_or(-1, |d| d.page as i32),
                to: d.and_then(|d| Some((d.left.unwrap_or(0.0), d.top?))),
                zoom: d.map_or(0.0, |d| d.zoom),
                named,
            };
            out.push(TocEntry {
                level,
                title,
                page: d.map_or(-1, |d| d.page as i32 + 1),
                dest,
            });
            if let Some(next) = item.get::<Dict<'_>>(b"Next") {
                stack.push((next, level));
            }
            if let Some(child) = item.get::<Dict<'_>>(b"First") {
                stack.push((child, level + 1));
            }
        }
        Ok(out)
    }
}
