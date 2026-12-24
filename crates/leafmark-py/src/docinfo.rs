//! Document-level records as PyMuPDF returns them: `metadata` (spec 03 §3) and `get_toc`
//! (spec 03 §4).

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use crate::errors::doc_error;
use crate::geom::Point;

/// A metadata dict with PyMuPDF's keys in its order.
pub fn metadata_dict<'py>(py: Python<'py>, m: &leafmark::Metadata) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    for (k, v) in [
        ("format", &m.format),
        ("title", &m.title),
        ("author", &m.author),
        ("subject", &m.subject),
        ("keywords", &m.keywords),
        ("creator", &m.creator),
        ("producer", &m.producer),
        ("creationDate", &m.creation_date),
        ("modDate", &m.mod_date),
        ("trapped", &m.trapped),
    ] {
        d.set_item(k, v)?;
    }
    d.set_item("encryption", m.encryption.as_deref())?;
    Ok(d)
}

/// One `get_toc()` entry: the list `[level, title, page]`.
pub fn toc_entry<'py>(
    py: Python<'py>,
    level: i64,
    title: &str,
    page: i64,
) -> PyResult<Bound<'py, PyList>> {
    let list = PyList::empty(py);
    list.append(level)?;
    list.append(title)?;
    list.append(page)?;
    Ok(list)
}

pub fn toc_list<'py>(
    py: Python<'py>,
    doc: &leafmark::Document,
    simple: bool,
) -> PyResult<Bound<'py, PyList>> {
    let toc = doc.toc().map_err(|e| match e {
        leafmark::Error::Encrypted => {
            PyValueError::new_err("cannot initialize - document still encrypted")
        }
        other => doc_error(&other),
    })?;
    let out = PyList::empty(py);
    for t in toc {
        let item = toc_entry(py, i64::from(t.level), &t.title, i64::from(t.page))?;
        if !simple {
            let d = PyDict::new(py);
            d.set_item("kind", t.dest.kind)?;
            d.set_item("xref", t.dest.xref)?;
            d.set_item("page", t.dest.page)?;
            let to = match (t.dest.to, usize::try_from(t.dest.page)) {
                (Some((x, y)), Ok(p)) => doc
                    .page_geom(p)
                    .map(|g| g.to_page.apply(x, y))
                    .unwrap_or_default(),
                _ => leafmark::geom::Point::default(),
            };
            d.set_item("to", Point::from_core(to))?;
            d.set_item("zoom", f64::from(t.dest.zoom))?;
            if let Some(n) = &t.dest.named {
                d.set_item("nameddest", n)?;
            }
            item.append(d)?;
        }
        out.append(item)?;
    }
    Ok(out)
}
