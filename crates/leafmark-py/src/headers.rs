//! `hdr_info`: a Python callable or object with `get_header_id` bridged into the core's
//! [`HeaderSource`], and the `IdentifyHeaders` / `TocHeaders` classes (spec 01 §4).

use std::sync::{Arc, Mutex};

use leafmark::api::{self, locate_span};
use leafmark::markdown::{self, prefix, HdrInfo, HeaderSource, Options, SpanRef};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList};

use crate::document::{read, Document};
use crate::errors::{convert_error, doc_error};
use crate::geom::{point_tuple, Rect};
use crate::kwargs::pages_arg;
use crate::page::Page;
use crate::textout::span_dict;

/// The level a `"## "`-style prefix stands for.
fn level_of(prefix: &str) -> u8 {
    u8::try_from(prefix.chars().take_while(|&c| c == '#').count().min(6)).unwrap_or(6)
}

/// A Python header hook. Called with the GIL re-acquired from whichever worker renders the page;
/// the first exception it raises is kept and re-raised when the conversion returns.
pub struct PyHeader {
    func: Py<PyAny>,
    doc: Py<Document>,
    error: Mutex<Option<PyErr>>,
}

impl PyHeader {
    /// `func(span, page=page)` → `"#"*n + " "` or `""`.
    pub fn new(func: Py<PyAny>, doc: Py<Document>) -> Self {
        Self {
            func,
            doc,
            error: Mutex::new(None),
        }
    }

    /// The exception the hook raised, if any.
    pub fn take_error(&self) -> Option<PyErr> {
        self.error.lock().ok().and_then(|mut e| e.take())
    }

    fn call(&self, py: Python<'_>, span: SpanRef<'_>) -> PyResult<u8> {
        let d = span_dict(py, span.page, span.span(), false)?;
        // pymupdf4llm hands hooks the span box as a Rect (the dict keeps its key position).
        d.set_item("bbox", Rect::from_core(span.bbox()))?;
        let place = locate_span(span.page, span.index);
        d.set_item("line", place.map_or(0, |p| p.line))?;
        d.set_item("block", place.map_or(0, |p| p.block))?;
        let dir = place.map_or(leafmark::geom::Point { x: 1.0, y: 0.0 }, |p| p.dir);
        d.set_item("dir", point_tuple(py, dir)?)?;
        let page = Page::load(self.doc.bind(py), span.page_number as usize)?;
        let kw = PyDict::new(py);
        kw.set_item("page", page)?;
        let out = self.func.bind(py).call((d,), Some(&kw))?;
        let s: String = out.extract().map_err(|_| {
            PyTypeError::new_err(format!(
                "hdr_info must return a str such as '## ' or '', not {}",
                out.get_type()
                    .name()
                    .map_or_else(|_| "?".into(), |n| n.to_string())
            ))
        })?;
        Ok(level_of(&s))
    }
}

impl HeaderSource for PyHeader {
    fn header_level(&self, span: SpanRef<'_>) -> u8 {
        if self.error.lock().map_or(true, |e| e.is_some()) {
            return 0;
        }
        Python::attach(|py| {
            self.call(py, span).unwrap_or_else(|e| {
                if let Ok(mut slot) = self.error.lock() {
                    slot.get_or_insert(e);
                }
                0
            })
        })
    }
}

/// `IdentifyHeaders(doc, pages=None, body_limit=12, max_levels=6)`.
#[pyclass(module = "leafmark", frozen)]
pub struct IdentifyHeaders {
    inner: Arc<markdown::IdentifyHeaders>,
}

/// `body_limit` and `max_levels` defaults: those of `hdr_info=None` in `markdown::Options`.
pub fn identify_defaults() -> (f32, u8) {
    match Options::default().hdr_info {
        HdrInfo::Identify {
            body_limit,
            max_levels,
        } => (body_limit, max_levels),
        _ => unreachable!("markdown::Options::default() uses the size scan"),
    }
}

/// The core header source behind a header object.
pub type Source = Arc<dyn HeaderSource + Send + Sync>;

impl IdentifyHeaders {
    /// The native header source.
    pub fn source(&self) -> Source {
        self.inner.clone()
    }
}

#[pymethods]
impl IdentifyHeaders {
    #[new]
    #[pyo3(signature = (doc, pages=None, body_limit=None, max_levels=None))]
    #[pyo3(text_signature = "(doc, pages=None, body_limit=12, max_levels=6)")]
    fn new(
        py: Python<'_>,
        doc: &Bound<'_, PyAny>,
        pages: Option<&Bound<'_, PyAny>>,
        body_limit: Option<f32>,
        max_levels: Option<i64>,
    ) -> PyResult<Self> {
        let (dl, dm) = identify_defaults();
        let max_levels = u8::try_from(max_levels.unwrap_or(i64::from(dm)))
            .map_err(|_| PyValueError::new_err("max_levels must be an integer between 1 and 6"))?;
        let (d, _) = crate::markdown::resolve_doc(py, doc)?;
        let sel = pages_arg(pages)?;
        let h = d.get().handle()?;
        let exec = crate::exec::for_threads(None)?;
        let inner = py.detach(|| {
            let doc = read(&h)?;
            api::identify_headers(&doc, &sel, body_limit.unwrap_or(dl), max_levels, &exec)
                .map_err(|e| convert_error(&e))
        })?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// `{rounded size: "#"*level + " "}`, largest size first.
    #[getter(header_id)]
    fn header_id_map<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        for &(size, level) in self.inner.header_id() {
            d.set_item(size, prefix(level))?;
        }
        Ok(d)
    }

    #[getter]
    fn body_limit(&self) -> i32 {
        self.inner.body_limit
    }

    #[pyo3(signature = (span, page=None))]
    fn get_header_id(
        &self,
        span: &Bound<'_, PyAny>,
        page: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<&'static str> {
        let _ = page;
        let size: f32 = span.get_item("size")?.extract()?;
        Ok(prefix(self.inner.level_for_size(size)))
    }
}

/// `TocHeaders(doc)`.
#[pyclass(module = "leafmark", frozen)]
pub struct TocHeaders {
    inner: Arc<markdown::TocHeaders>,
    toc: Vec<markdown::TocEntry>,
}

impl TocHeaders {
    /// The native header source.
    pub fn source(&self) -> Source {
        self.inner.clone()
    }
}

#[pymethods]
impl TocHeaders {
    #[new]
    fn new(py: Python<'_>, doc: &Bound<'_, PyAny>) -> PyResult<Self> {
        let (d, _) = crate::markdown::resolve_doc(py, doc)?;
        let h = d.get().handle()?;
        let toc = api::markdown_toc(&*read(&h)?).map_err(|e| doc_error(&e))?;
        Ok(Self {
            inner: Arc::new(markdown::TocHeaders::new(&toc)),
            toc,
        })
    }

    /// `[[level, title, page], ...]` as `get_toc()` returns it.
    #[getter(TOC)]
    fn toc<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let out = PyList::empty(py);
        for e in &self.toc {
            out.append(crate::docinfo::toc_entry(
                py,
                i64::from(e.level),
                &e.title,
                e.page,
            )?)?;
        }
        Ok(out)
    }

    #[pyo3(signature = (span, page=None))]
    fn get_header_id(
        &self,
        span: &Bound<'_, PyAny>,
        page: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<&'static str> {
        let page = page
            .filter(|p| !p.is_none())
            .ok_or_else(|| PyValueError::new_err("TocHeaders.get_header_id needs the page"))?;
        let number: u32 = match page.extract::<u32>() {
            Ok(n) => n,
            Err(_) => page.getattr("number")?.extract()?,
        };
        let text: String = span.get_item("text")?.extract()?;
        Ok(prefix(api::toc_header_level(&self.inner, number, &text)))
    }
}
