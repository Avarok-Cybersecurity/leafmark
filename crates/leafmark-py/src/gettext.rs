//! `Page.get_text(option, ...)` and the parallel `Document.get_text_pages(...)` (spec 03 §6).
//! Extraction runs without the GIL; only the conversion to Python objects holds it.

use leafmark::exec::Executor;
use leafmark::options::flags::TEXT_DEHYPHENATE;
use leafmark::stext::{self, TextPage};
use leafmark::{ExtractOptions, Mode};
use pyo3::exceptions::{PyAssertionError, PyNotImplementedError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyList};

use crate::document::{read, Document, Shared};
use crate::errors::doc_error;
use crate::textout::{blocks_list, page_dict, words_list, ImageData};

/// A `get_text` output form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Output {
    Text,
    Blocks,
    Words,
    Dict,
    RawDict,
    Json,
    RawJson,
}

impl Output {
    fn parse(option: &str) -> PyResult<Self> {
        Ok(match option.to_ascii_lowercase().as_str() {
            "text" => Self::Text,
            "blocks" => Self::Blocks,
            "words" => Self::Words,
            "dict" => Self::Dict,
            "rawdict" => Self::RawDict,
            "json" => Self::Json,
            "rawjson" => Self::RawJson,
            o @ ("html" | "xhtml" | "xml") => {
                return Err(PyNotImplementedError::new_err(format!(
                    "get_text('{o}') is not implemented by leafmark; use text, blocks, words, dict, rawdict, json or rawjson"
                )))
            }
            // PyMuPDF 2.3 raises a bare AssertionError for an unknown option (spec 03 §6).
            _ => return Err(PyAssertionError::new_err(())),
        })
    }

    fn mode(self) -> Mode {
        match self {
            Self::Text => Mode::Text,
            Self::Blocks => Mode::Blocks,
            Self::Words => Mode::Words,
            Self::Dict | Self::Json => Mode::Dict,
            Self::RawDict | Self::RawJson => Mode::RawDict,
        }
    }
}

/// One parsed `get_text` call.
pub struct Request {
    out: Output,
    opts: ExtractOptions,
    sort: bool,
    delimiters: String,
}

impl Request {
    /// Validates the arguments; `flags=None` means the option's PyMuPDF default.
    pub fn new(
        option: &str,
        clip: Option<leafmark::geom::Rect>,
        flags: Option<u32>,
        sort: bool,
        delimiters: Option<String>,
    ) -> PyResult<Self> {
        let out = Output::parse(option)?;
        if sort && !matches!(out, Output::Text | Output::Blocks | Output::Words) {
            return Err(PyNotImplementedError::new_err(
                "leafmark supports sort=True for text, blocks and words",
            ));
        }
        let mode = out.mode();
        Ok(Self {
            out,
            opts: ExtractOptions {
                flags: flags.unwrap_or_else(|| mode.default_flags()),
                clip,
                ..ExtractOptions::for_mode(mode)
            },
            sort,
            delimiters: delimiters.unwrap_or_default(),
        })
    }

    /// Converts one extracted page.
    pub fn render<'py>(&self, py: Python<'py>, page: &TextPage) -> PyResult<Bound<'py, PyAny>> {
        let dehyphenate = self.opts.has(TEXT_DEHYPHENATE);
        Ok(match self.out {
            Output::Text => stext::text(page, dehyphenate, self.sort)
                .into_pyobject(py)?
                .into_any(),
            Output::Blocks => {
                blocks_list(py, &stext::blocks(page, dehyphenate, self.sort))?.into_any()
            }
            Output::Words => {
                words_list(py, &stext::words(page, &self.delimiters, self.sort))?.into_any()
            }
            Output::Dict => page_dict(py, page, false, ImageData::Bytes)?.into_any(),
            Output::RawDict => page_dict(py, page, true, ImageData::Bytes)?.into_any(),
            Output::Json | Output::RawJson => {
                let d = page_dict(py, page, self.out == Output::RawJson, ImageData::Base64)?;
                let kw = pyo3::types::PyDict::new(py);
                kw.set_item("indent", 1)?;
                kw.set_item("separators", (",", ":"))?;
                py.import("json")?.call_method("dumps", (d,), Some(&kw))?
            }
        })
    }

    /// Extracts page `index` without the GIL, then converts it.
    pub fn one<'py>(
        &self,
        py: Python<'py>,
        h: &Shared,
        index: usize,
    ) -> PyResult<Bound<'py, PyAny>> {
        let opts = self.opts;
        let page = py.detach(|| -> PyResult<TextPage> {
            let doc = read(h)?;
            doc.extract_page(index, &opts)
                .map(|p| p.text)
                .map_err(|e| doc_error(&e))
        })?;
        self.render(py, &page)
    }
}

/// `Document.get_text_pages`: every page extracted in parallel, one result per page in order.
pub fn all_pages<'py>(
    doc: &Bound<'py, Document>,
    option: &str,
    flags: Option<u32>,
    sort: bool,
    threads: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyList>> {
    let py = doc.py();
    let req = Request::new(option, None, flags, sort, None)?;
    let exec = crate::exec::for_threads(crate::exec::threads_arg(threads)?)?;
    let h = doc.get().handle()?;
    let opts = req.opts;
    let pages = py.detach(|| -> PyResult<Vec<TextPage>> {
        let d = read(&h)?;
        exec.map_pages(d.page_count(), |i| d.extract_page(i, &opts).map(|p| p.text))
            .into_iter()
            .map(|r| r.map_err(|e| doc_error(&e)))
            .collect()
    })?;
    let out = PyList::empty(py);
    for p in &pages {
        out.append(req.render(py, p)?)?;
    }
    Ok(out)
}
