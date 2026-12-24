//! `leafmark.Page`: PyMuPDF's page surface for text (spec 03 §5–6).

use leafmark::doc::PageGeom;
use pyo3::exceptions::{PyAssertionError, PyNotImplementedError};
use pyo3::prelude::*;
use pyo3::types::PyAny;

use crate::document::{read, Document};
use crate::errors::doc_error;
use crate::geom::{rect_arg, Rect};
use crate::gettext::Request;

/// One page of a [`Document`].
#[pyclass(module = "leafmark", frozen)]
pub struct Page {
    doc: Py<Document>,
    number: usize,
    geom: PageGeom,
}

impl Page {
    /// Page `index` (already range-checked) of `doc`.
    pub fn load(doc: &Bound<'_, Document>, index: usize) -> PyResult<Self> {
        let h = doc.get().handle()?;
        let geom = read(&h)?.page_geom(index).map_err(|e| doc_error(&e))?;
        Ok(Self {
            doc: doc.clone().unbind(),
            number: index,
            geom,
        })
    }
}

#[pymethods]
impl Page {
    /// 0-based page number.
    #[getter]
    fn number(&self) -> usize {
        self.number
    }

    /// The CropBox size after rotation, origin (0, 0).
    #[getter]
    fn rect(&self) -> Rect {
        Rect::from_core(self.geom.rect)
    }

    /// Same as `rect`.
    fn bound(&self) -> Rect {
        Rect::from_core(self.geom.rect)
    }

    #[getter]
    fn rotation(&self) -> u16 {
        self.geom.rotation
    }

    #[getter]
    fn mediabox(&self) -> Rect {
        Rect::from_core(self.geom.mediabox)
    }

    #[getter]
    fn cropbox(&self) -> Rect {
        Rect::from_core(self.geom.cropbox)
    }

    /// The document the page belongs to.
    #[getter]
    fn parent(&self, py: Python<'_>) -> Py<Document> {
        self.doc.clone_ref(py)
    }

    // The parameter list is PyMuPDF's `get_text` signature.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (option="text", *, clip=None, flags=None, textpage=None, sort=false, delimiters=None))]
    fn get_text<'py>(
        &self,
        py: Python<'py>,
        option: &str,
        clip: Option<&Bound<'py, PyAny>>,
        flags: Option<u32>,
        textpage: Option<&Bound<'py, PyAny>>,
        sort: bool,
        delimiters: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if textpage.is_some_and(|t| !t.is_none()) {
            return Err(PyNotImplementedError::new_err(
                "leafmark has no TextPage objects; call get_text without textpage",
            ));
        }
        let clip = clip.filter(|c| !c.is_none()).map(rect_arg).transpose()?;
        let req = Request::new(option, clip, flags, sort, delimiters)?;
        let h = self
            .doc
            .get()
            .handle()
            .map_err(|_| PyAssertionError::new_err("page is None"))?;
        req.one(py, &h, self.number)
    }

    fn __repr__(&self) -> String {
        let name = self.doc.get().name_str().unwrap_or("").to_owned();
        format!("page {} of <{name}>", self.number)
    }
}
