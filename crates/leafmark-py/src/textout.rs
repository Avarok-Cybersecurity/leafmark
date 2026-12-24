//! Structured text as PyMuPDF returns it (spec 03 §6): tuples for `blocks` and `words`, dicts
//! with the exact key order for `dict`/`rawdict`. Floats are the core's single-precision values
//! widened to `float`, as PyMuPDF reports them.

use leafmark::stext::{Block, BlockKind, BlockTuple, ImageInfo, Span, TextPage, WordTuple};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyTuple};

use crate::geom::{point_tuple, rect_tuple};

/// `xres`/`yres` of image records: MuPDF's value for images without resolution information.
pub const DEFAULT_RESOLUTION: u32 = 96;

/// How image pixels appear: `dict` carries bytes, `json` base64 text (empty until phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageData {
    /// `bytes`.
    Bytes,
    /// `str`.
    Base64,
}

fn f(v: f32) -> f64 {
    f64::from(v)
}

/// One span: `size, flags, bidi, char_flags, font, color, alpha, ascender, descender,
/// text|chars, origin, bbox`.
pub fn span_dict<'py>(
    py: Python<'py>,
    page: &TextPage,
    s: &Span,
    raw: bool,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("size", f(s.size))?;
    d.set_item("flags", s.flags)?;
    d.set_item("bidi", s.bidi)?;
    d.set_item("char_flags", s.char_flags)?;
    d.set_item("font", &*s.font)?;
    d.set_item("color", s.color)?;
    d.set_item("alpha", s.alpha)?;
    d.set_item("ascender", f(s.ascender))?;
    d.set_item("descender", f(s.descender))?;
    let chars = &page.chars[s.chars.start as usize..s.chars.end as usize];
    if raw {
        let list = PyList::empty(py);
        for c in chars {
            let cd = PyDict::new(py);
            cd.set_item("origin", point_tuple(py, c.origin)?)?;
            cd.set_item("bbox", rect_tuple(py, c.bbox)?)?;
            cd.set_item("c", c.c.to_string())?;
            cd.set_item("synthetic", c.synthetic)?;
            list.append(cd)?;
        }
        d.set_item("chars", list)?;
    } else {
        d.set_item("text", chars.iter().map(|c| c.c).collect::<String>())?;
    }
    d.set_item("origin", point_tuple(py, s.origin)?)?;
    d.set_item("bbox", rect_tuple(py, s.bbox)?)?;
    Ok(d)
}

fn text_block<'py>(
    py: Python<'py>,
    page: &TextPage,
    b: &Block,
    lines: std::ops::Range<u32>,
    raw: bool,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("type", 0)?;
    d.set_item("number", b.number)?;
    d.set_item("flags", 0)?;
    d.set_item("bbox", rect_tuple(py, b.bbox)?)?;
    let out = PyList::empty(py);
    for l in &page.lines[lines.start as usize..lines.end as usize] {
        let ld = PyDict::new(py);
        let spans = PyList::empty(py);
        for s in &page.spans[l.spans.start as usize..l.spans.end as usize] {
            spans.append(span_dict(py, page, s, raw)?)?;
        }
        ld.set_item("spans", spans)?;
        ld.set_item("wmode", l.wmode)?;
        ld.set_item("dir", point_tuple(py, l.dir)?)?;
        ld.set_item("bbox", rect_tuple(py, l.bbox)?)?;
        out.append(ld)?;
    }
    d.set_item("lines", out)?;
    Ok(d)
}

fn image_block<'py>(
    py: Python<'py>,
    b: &Block,
    i: &ImageInfo,
    data: ImageData,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("type", 1)?;
    d.set_item("number", b.number)?;
    d.set_item("bbox", rect_tuple(py, b.bbox)?)?;
    d.set_item("width", i.width)?;
    d.set_item("height", i.height)?;
    d.set_item("ext", "")?;
    d.set_item("colorspace", i.colorspace)?;
    d.set_item("xres", DEFAULT_RESOLUTION)?;
    d.set_item("yres", DEFAULT_RESOLUTION)?;
    d.set_item("bpc", i.bpc)?;
    d.set_item("transform", transform(py, &i.transform)?)?;
    d.set_item("size", 0)?;
    match data {
        ImageData::Bytes => d.set_item("image", PyBytes::new(py, b""))?,
        ImageData::Base64 => d.set_item("image", "")?,
    }
    d.set_item("mask", py.None())?;
    Ok(d)
}

/// An image matrix as a 6-tuple.
pub fn transform<'py>(py: Python<'py>, m: &[f32; 6]) -> PyResult<Bound<'py, PyTuple>> {
    PyTuple::new(py, m.iter().map(|&v| f(v)))
}

/// `get_text("dict")` / `"rawdict"`: `{"width", "height", "blocks"}`.
pub fn page_dict<'py>(
    py: Python<'py>,
    page: &TextPage,
    raw: bool,
    data: ImageData,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("width", f(page.width))?;
    d.set_item("height", f(page.height))?;
    let blocks = PyList::empty(py);
    for b in &page.blocks {
        match &b.kind {
            BlockKind::Text(r) => blocks.append(text_block(py, page, b, r.clone(), raw)?)?,
            BlockKind::Image(i) => blocks.append(image_block(py, b, i, data)?)?,
        }
    }
    d.set_item("blocks", blocks)?;
    Ok(d)
}

/// `get_text("blocks")`: `(x0, y0, x1, y1, text, block_no, block_type)`.
pub fn blocks_list<'py>(py: Python<'py>, v: &[BlockTuple]) -> PyResult<Bound<'py, PyList>> {
    let out = PyList::empty(py);
    for b in v {
        let r = b.bbox;
        let t = (
            f(r.x0),
            f(r.y0),
            f(r.x1),
            f(r.y1),
            &b.text,
            b.number,
            b.kind,
        );
        out.append(t)?;
    }
    Ok(out)
}

/// `get_text("words")`: `(x0, y0, x1, y1, word, block_no, line_no, word_no)`.
pub fn words_list<'py>(py: Python<'py>, v: &[WordTuple]) -> PyResult<Bound<'py, PyList>> {
    let out = PyList::empty(py);
    for w in v {
        out.append(word_tuple(py, w.bbox, &w.text, w.block, w.line, w.word)?)?;
    }
    Ok(out)
}

/// One `words` tuple.
pub fn word_tuple<'py>(
    py: Python<'py>,
    r: leafmark::geom::Rect,
    text: &str,
    block: u32,
    line: u32,
    word: u32,
) -> PyResult<Bound<'py, PyTuple>> {
    (f(r.x0), f(r.y0), f(r.x1), f(r.y1), text, block, line, word).into_pyobject(py)
}
