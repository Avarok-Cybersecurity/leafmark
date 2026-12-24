//! `to_markdown(doc, **kwargs)` (spec 01 §3, §5): input resolution, the conversion without the
//! GIL on the chosen executor, and the `page_chunks` dicts with the exact key order.

use leafmark::convert;
use leafmark::markdown::PageChunk;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList};

use crate::docinfo::{metadata_dict, toc_entry};
use crate::document::{read, Document};
use crate::errors::convert_error;
use crate::geom::{rect_tuple, Rect};
use crate::kwargs;
use crate::source;
use crate::textout::{transform, word_tuple, DEFAULT_RESOLUTION};

/// The `doc` argument: a `leafmark.Document`, a path (`str`/`os.PathLike`), or any object with
/// `tobytes()` (such as a `pymupdf.Document`). Returns the document and `metadata["file_path"]`.
pub fn resolve_doc<'py>(
    py: Python<'py>,
    doc: &Bound<'py, PyAny>,
) -> PyResult<(Bound<'py, Document>, Option<String>)> {
    if let Ok(d) = doc.cast::<Document>() {
        let name = d.get().name_str().map(str::to_owned);
        return Ok((d.clone(), name));
    }
    let os = py.import("os")?;
    let path_like = os.getattr("PathLike")?;
    if doc.is_instance_of::<pyo3::types::PyString>() || doc.is_instance(&path_like)? {
        let src = source::from_path(py, doc)?;
        let name = src.name.clone();
        return Ok((Bound::new(py, Document::from_source(py, src)?)?, name));
    }
    if doc.hasattr("tobytes")? {
        let src = source::from_stream(py, &doc.call_method0("tobytes")?)?;
        let name = doc
            .getattr("name")
            .ok()
            .and_then(|n| n.extract::<String>().ok());
        return Ok((Bound::new(py, Document::from_source(py, src)?)?, name));
    }
    Err(PyTypeError::new_err(format!(
        "bad filename: type(filename)={} filename={}.",
        doc.get_type().repr()?,
        doc.repr()?
    )))
}

fn chunk_dict<'py>(
    py: Python<'py>,
    meta: &Bound<'py, PyDict>,
    c: &PageChunk,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    let m = meta.copy()?;
    m.set_item("page", c.page)?;
    d.set_item("metadata", m)?;
    let toc = PyList::empty(py);
    for e in &c.toc_items {
        toc.append(toc_entry(
            py,
            i64::from(e.level),
            &e.title,
            i64::from(e.page),
        )?)?;
    }
    d.set_item("toc_items", toc)?;
    let tables = PyList::empty(py);
    for t in &c.tables {
        let td = PyDict::new(py);
        td.set_item("bbox", rect_tuple(py, t.bbox)?)?;
        td.set_item("rows", t.rows)?;
        td.set_item("columns", t.columns)?;
        tables.append(td)?;
    }
    d.set_item("tables", tables)?;
    let images = PyList::empty(py);
    for (number, i) in c.images.iter().enumerate() {
        let id = PyDict::new(py);
        id.set_item("number", number)?;
        id.set_item("bbox", Rect::from_core(i.bbox))?;
        id.set_item("transform", transform(py, &i.transform)?)?;
        id.set_item("width", i.width)?;
        id.set_item("height", i.height)?;
        id.set_item("colorspace", i.colorspace)?;
        id.set_item("cs-name", &i.cs_name)?;
        id.set_item("xres", DEFAULT_RESOLUTION)?;
        id.set_item("yres", DEFAULT_RESOLUTION)?;
        id.set_item("bpc", i.bpc)?;
        id.set_item("size", 0)?;
        id.set_item("has-mask", false)?;
        images.append(id)?;
    }
    d.set_item("images", images)?;
    let graphics = PyList::new(py, c.graphics.iter().map(|&r| Rect::from_core(r)))?;
    d.set_item("graphics", graphics)?;
    d.set_item("text", &c.text)?;
    let words = PyList::empty(py);
    for w in &c.words {
        words.append(word_tuple(
            py, w.bbox, &w.text, w.block_no, w.line_no, w.word_no,
        )?)?;
    }
    d.set_item("words", words)?;
    Ok(d)
}

/// Runs the conversion; `page_chunks` (or `extract_words`) returns `list[dict]`, else `str`.
#[pyfunction]
#[pyo3(signature = (doc, **kwargs))]
pub fn to_markdown<'py>(
    py: Python<'py>,
    doc: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let (d, file_path) = resolve_doc(py, doc)?;
    let p = kwargs::parse(&d, kwargs)?;
    let exec = crate::exec::for_threads(p.threads)?;
    let h = d.get().handle()?;
    let o = &p.options;
    let hook_error = || p.hook.as_ref().and_then(|h| h.take_error());
    if !(o.page_chunks || o.extract_words) {
        let s = py.detach(|| {
            let doc = read(&h)?;
            convert::to_markdown(&doc, o, &exec).map_err(|e| convert_error(&e))
        });
        if let Some(e) = hook_error() {
            return Err(e);
        }
        return Ok(s?.into_pyobject(py)?.into_any());
    }
    let chunks = py.detach(|| {
        let doc = read(&h)?;
        convert::to_page_chunks(&doc, o, &exec).map_err(|e| convert_error(&e))
    });
    if let Some(e) = hook_error() {
        return Err(e);
    }
    let chunks = chunks?;
    let doc = read(&h)?;
    let meta = match doc.metadata() {
        Some(m) => metadata_dict(py, &m)?,
        None => PyDict::new(py),
    };
    meta.set_item("file_path", file_path)?;
    meta.set_item("page_count", doc.page_count())?;
    let out = PyList::empty(py);
    for c in &chunks {
        out.append(chunk_dict(py, &meta, c)?)?;
    }
    Ok(out.into_any())
}

/// `{keyword: default}` of `to_markdown`, from `markdown::Options::default()`.
#[pyfunction]
pub fn _markdown_defaults(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    kwargs::defaults(py)
}

/// `(body_limit, max_levels)` defaults of `IdentifyHeaders`.
#[pyfunction]
pub fn _header_defaults() -> (f32, u8) {
    crate::headers::identify_defaults()
}
