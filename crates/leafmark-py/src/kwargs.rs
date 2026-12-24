//! `to_markdown` keywords → [`markdown::Options`]. Every default comes from
//! `markdown::Options::default()` (the one table); [`defaults`] exports it so the Python
//! signature is generated from it. Keywords pymupdf4llm accepts but leafmark has no use for, and
//! unknown keywords, are ignored as the target ignores them (design 01, choice 6).

use std::sync::Arc;

use leafmark::markdown::{HdrInfo, Margins, Options, PageSelection, TableOutput, TableStrategy};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict};

use crate::document::Document;
use crate::headers::{IdentifyHeaders, PyHeader, TocHeaders};

/// A single-precision option value as Python shows it: `612` not `612.0`, `0.05` not
/// `0.05000000074505806`.
fn num(py: Python<'_>, v: f32) -> PyResult<Bound<'_, PyAny>> {
    if v.fract() == 0.0 && v.abs() < 1e9 {
        return Ok((v as i64).into_pyobject(py)?.into_any());
    }
    let shortest: f64 = v.to_string().parse().unwrap_or(f64::from(v));
    Ok(shortest.into_pyobject(py)?.into_any())
}

fn strategy_name(s: TableStrategy) -> Option<&'static str> {
    match s {
        TableStrategy::LinesStrict => Some("lines_strict"),
        TableStrategy::Lines => Some("lines"),
        TableStrategy::Disabled => None,
    }
}

/// `{keyword: default}` in signature order, from `markdown::Options::default()`.
pub fn defaults(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let o = Options::default();
    let d = PyDict::new(py);
    d.set_item("pages", py.None())?;
    d.set_item("hdr_info", py.None())?;
    d.set_item("write_images", o.write_images)?;
    d.set_item("embed_images", o.embed_images)?;
    d.set_item("ignore_images", o.ignore_images)?;
    d.set_item("ignore_graphics", o.ignore_graphics)?;
    d.set_item("detect_bg_color", o.detect_bg_color)?;
    d.set_item("image_path", &o.image_path)?;
    d.set_item("image_format", &o.image_format)?;
    d.set_item("image_size_limit", num(py, o.image_size_limit)?)?;
    d.set_item("filename", o.filename.as_deref())?;
    d.set_item("force_text", o.force_text)?;
    d.set_item("page_chunks", o.page_chunks)?;
    d.set_item("page_separators", o.page_separators)?;
    let m = o.margins;
    if m == Margins::uniform(m.left) {
        d.set_item("margins", num(py, m.left)?)?;
    } else {
        d.set_item("margins", (m.left, m.top, m.right, m.bottom))?;
    }
    d.set_item("dpi", o.dpi)?;
    d.set_item("page_width", num(py, o.page_width)?)?;
    d.set_item(
        "page_height",
        o.page_height.map(|h| num(py, h)).transpose()?,
    )?;
    d.set_item("table_strategy", strategy_name(o.table_strategy))?;
    d.set_item(
        "table_output",
        match o.table_output {
            TableOutput::Markdown => "markdown",
            TableOutput::Html => "html",
        },
    )?;
    d.set_item("graphics_limit", o.graphics_limit)?;
    d.set_item("fontsize_limit", num(py, o.fontsize_limit)?)?;
    d.set_item("ignore_code", o.ignore_code)?;
    d.set_item("extract_words", o.extract_words)?;
    d.set_item("show_progress", o.show_progress)?;
    d.set_item("use_glyphs", o.use_glyphs)?;
    d.set_item("ignore_alpha", o.ignore_alpha)?;
    d.set_item("threads", py.None())?;
    Ok(d)
}

fn margins(v: &Bound<'_, PyAny>) -> PyResult<Margins> {
    let values: Vec<f32> = match v.extract::<f32>() {
        Ok(m) => vec![m],
        Err(_) => v.extract()?,
    };
    Margins::from_values(&values)
        .map_err(|_| PyValueError::new_err("margins must be one, two or four floats"))
}

fn table_strategy(v: &Bound<'_, PyAny>) -> PyResult<TableStrategy> {
    if v.is_none() {
        return Ok(TableStrategy::Disabled);
    }
    match v.extract::<String>()?.as_str() {
        "lines_strict" => Ok(TableStrategy::LinesStrict),
        "lines" => Ok(TableStrategy::Lines),
        other => Err(PyValueError::new_err(format!(
            "table_strategy must be 'lines_strict', 'lines' or None, not '{other}'"
        ))),
    }
}

fn table_output(v: &Bound<'_, PyAny>) -> PyResult<TableOutput> {
    match v.extract::<String>().ok().as_deref() {
        Some("markdown") => Ok(TableOutput::Markdown),
        Some("html") => Ok(TableOutput::Html),
        _ => Err(PyValueError::new_err(
            "'table_output' must be 'markdown' or 'html'.",
        )),
    }
}

fn opt<'py, T: for<'a> FromPyObject<'a, 'py, Error = PyErr>>(
    v: &Bound<'py, PyAny>,
) -> PyResult<Option<T>> {
    if v.is_none() {
        Ok(None)
    } else {
        v.extract().map(Some)
    }
}

/// A parsed call: the options, `threads`, and the Python header hook to collect errors from.
pub struct Parsed {
    pub options: Options,
    pub threads: Option<usize>,
    pub hook: Option<Arc<PyHeader>>,
}

/// Reads the keywords; absent ones keep `markdown::Options::default()`.
pub fn parse(doc: &Bound<'_, Document>, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<Parsed> {
    let mut o = Options::default();
    let mut threads = None;
    let mut hook = None;
    let Some(kw) = kwargs else {
        return Ok(Parsed {
            options: o,
            threads,
            hook,
        });
    };
    let py = doc.py();
    for key in defaults(py)?.keys() {
        let key: String = key.extract()?;
        let Some(v) = kw.get_item(&key)? else {
            continue;
        };
        match key.as_str() {
            "pages" => o.pages = pages_arg(Some(&v))?,
            "hdr_info" => (o.hdr_info, hook) = hdr_info_arg(doc, &v)?,
            "write_images" => o.write_images = v.is_truthy()?,
            "embed_images" => o.embed_images = v.is_truthy()?,
            "ignore_images" => o.ignore_images = v.is_truthy()?,
            "ignore_graphics" => o.ignore_graphics = v.is_truthy()?,
            "detect_bg_color" => o.detect_bg_color = v.is_truthy()?,
            "image_path" => o.image_path = v.extract()?,
            "image_format" => o.image_format = v.extract()?,
            "image_size_limit" => o.image_size_limit = v.extract()?,
            "filename" => o.filename = opt(&v)?,
            "force_text" => o.force_text = v.is_truthy()?,
            "page_chunks" => o.page_chunks = v.is_truthy()?,
            "page_separators" => o.page_separators = v.is_truthy()?,
            "margins" => o.margins = margins(&v)?,
            "dpi" => o.dpi = v.extract()?,
            "page_width" => o.page_width = v.extract()?,
            "page_height" => o.page_height = opt(&v)?,
            "table_strategy" => o.table_strategy = table_strategy(&v)?,
            "table_output" => o.table_output = table_output(&v)?,
            "graphics_limit" => o.graphics_limit = opt(&v)?,
            "fontsize_limit" => o.fontsize_limit = v.extract()?,
            "ignore_code" => o.ignore_code = v.is_truthy()?,
            "extract_words" => o.extract_words = v.is_truthy()?,
            "show_progress" => o.show_progress = v.is_truthy()?,
            "use_glyphs" => o.use_glyphs = v.is_truthy()?,
            "ignore_alpha" => o.ignore_alpha = v.is_truthy()?,
            "threads" => threads = crate::exec::threads_arg(Some(&v))?,
            _ => unreachable!("every defaults() keyword has an arm"),
        }
    }
    Ok(Parsed {
        options: o,
        threads,
        hook,
    })
}

/// `pages=` of the header classes and `to_markdown`: `None` or an iterable of ints.
pub fn pages_arg(pages: Option<&Bound<'_, PyAny>>) -> PyResult<PageSelection> {
    match pages.filter(|p| !p.is_none()) {
        None => Ok(PageSelection::All),
        Some(p) => Ok(PageSelection::List(
            p.try_iter()?
                .map(|x| x.and_then(|x| x.extract::<i64>()))
                .collect::<PyResult<_>>()?,
        )),
    }
}

/// `hdr_info` → the core choice, plus the Python hook (if any) to collect errors from.
pub fn hdr_info_arg(
    doc: &Bound<'_, Document>,
    v: &Bound<'_, PyAny>,
) -> PyResult<(HdrInfo, Option<Arc<PyHeader>>)> {
    if v.is_none() || v.is_instance_of::<pyo3::types::PyBool>() && v.is_truthy()? {
        return Ok((Options::default().hdr_info, None));
    }
    if !v.is_truthy()? && v.is_instance_of::<pyo3::types::PyBool>() {
        return Ok((HdrInfo::Disabled, None));
    }
    if let Ok(ih) = v.cast::<IdentifyHeaders>() {
        return Ok((HdrInfo::Custom(ih.get().source()), None));
    }
    if let Ok(th) = v.cast::<TocHeaders>() {
        return Ok((HdrInfo::Custom(th.get().source()), None));
    }
    let func = if v.hasattr("get_header_id")? {
        v.getattr("get_header_id")?
    } else if v.is_callable() {
        v.clone()
    } else {
        return Err(PyTypeError::new_err(
            "hdr_info must be None, False, a callable or an object with get_header_id",
        ));
    };
    let hook = Arc::new(PyHeader::new(func.unbind(), doc.clone().unbind()));
    Ok((HdrInfo::Custom(hook.clone()), Some(hook)))
}
