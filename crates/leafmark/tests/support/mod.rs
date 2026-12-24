//! Test-only PDF writer: one page, uncompressed content, explicit fonts and extra objects.
//! Object numbers: 1 catalog, 2 pages, 3 page, 4 content, then fonts in order, then extras.
#![allow(dead_code)]

use std::fmt::Write as _;
use std::sync::Arc;

use leafmark::{Document, ExtractOptions, Mode, PageContent};

pub const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";

#[derive(Default)]
pub struct Page<'a> {
    pub content: &'a [u8],
    pub fonts: Vec<(&'a str, String)>,
    /// Extra entries for the page dictionary (e.g. `/CropBox [...]`).
    pub page_extra: &'a str,
    /// Extra entries for the catalog.
    pub catalog_extra: &'a str,
    /// Extra resource entries (e.g. `/XObject << /Fx 7 0 R >>`).
    pub resources_extra: &'a str,
    /// Objects numbered after the fonts.
    pub extra_objects: Vec<Vec<u8>>,
}

impl<'a> Page<'a> {
    pub fn new(content: &'a str) -> Self {
        Self {
            content: content.as_bytes(),
            fonts: vec![("F1", HELVETICA.into())],
            ..Self::default()
        }
    }

    /// The object number the first extra object gets.
    pub fn first_extra(&self) -> usize {
        5 + self.fonts.len()
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut fres = String::new();
        for (i, (name, _)) in self.fonts.iter().enumerate() {
            write!(fres, "/{name} {} 0 R ", 5 + i).unwrap();
        }
        let mut objs: Vec<Vec<u8>> = vec![
            format!("<< /Type /Catalog /Pages 2 0 R {} >>", self.catalog_extra).into_bytes(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
                 /Resources << /Font << {fres}>> {} >> {} >>",
                self.resources_extra, self.page_extra
            )
            .into_bytes(),
            stream(self.content, ""),
        ];
        objs.extend(self.fonts.iter().map(|(_, f)| f.clone().into_bytes()));
        objs.extend(self.extra_objects.iter().cloned());
        assemble(&objs)
    }
}

/// `<< /Length n extra >> stream ... endstream`.
pub fn stream(data: &[u8], extra: &str) -> Vec<u8> {
    let mut v = format!("<< /Length {} {extra} >>\nstream\n", data.len()).into_bytes();
    v.extend_from_slice(data);
    v.extend_from_slice(b"\nendstream");
    v
}

pub fn assemble(objs: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

pub fn open(pdf: Vec<u8>) -> Document {
    Document::from_bytes(Arc::from(pdf)).expect("open")
}

pub fn extract(pdf: Vec<u8>, mode: Mode) -> PageContent {
    open(pdf)
        .extract_page(0, &ExtractOptions::for_mode(mode))
        .expect("page 0")
}

/// `get_text("text")` with default flags.
pub fn text(pdf: Vec<u8>) -> String {
    leafmark::stext::text(&extract(pdf, Mode::Text).text, false, false)
}

/// `get_text("text")` of a one-page PDF with Helvetica as F1.
pub fn text_of(content: &str) -> String {
    text(Page::new(content).bytes())
}

/// Span texts per line, from `dict`.
pub fn spans(pdf: Vec<u8>) -> Vec<Vec<String>> {
    let p = extract(pdf, Mode::Dict).text;
    p.lines
        .iter()
        .map(|l| {
            p.spans[l.spans.start as usize..l.spans.end as usize]
                .iter()
                .map(|s| {
                    p.chars[s.chars.start as usize..s.chars.end as usize]
                        .iter()
                        .map(|c| c.c)
                        .collect()
                })
                .collect()
        })
        .collect()
}
