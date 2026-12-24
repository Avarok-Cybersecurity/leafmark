//! `leafmark.Document` / `leafmark.open`: PyMuPDF's document surface for text (spec 03 §1–4).

use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard};

use pyo3::exceptions::{PyAssertionError, PyIndexError, PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyBytes, PyDict, PyList};

use crate::docinfo::{metadata_dict, toc_list};
use crate::errors::{Origin, CLOSED};
use crate::ident::Ident;
use crate::page::Page;
use crate::source::{self, Source};

/// The core document, shared with pages and with work running without the GIL.
pub type Shared = Arc<RwLock<leafmark::Document>>;

/// Read access to a shared document.
pub fn read(h: &Shared) -> PyResult<RwLockReadGuard<'_, leafmark::Document>> {
    h.read()
        .map_err(|_| PyRuntimeError::new_err("leafmark document lock poisoned"))
}

/// An open PDF.
#[pyclass(module = "leafmark", frozen)]
pub struct Document {
    inner: Mutex<Option<Shared>>,
    data: Arc<[u8]>,
    name: Option<String>,
    ident: Ident,
}

impl Document {
    /// Opens `src`.
    pub fn from_source(py: Python<'_>, src: Source) -> PyResult<Self> {
        let doc = src.open(py)?;
        Ok(Self {
            inner: Mutex::new(Some(Arc::new(RwLock::new(doc)))),
            ident: Ident::next(matches!(src.origin, Origin::Stream)),
            data: src.data,
            name: src.name,
        })
    }

    /// The core document, or `ValueError('document closed')`.
    pub fn handle(&self) -> PyResult<Shared> {
        self.inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("leafmark document lock poisoned"))?
            .clone()
            .ok_or_else(|| PyValueError::new_err(CLOSED))
    }

    /// `name` as PyMuPDF reports it.
    pub fn name_str(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// How `repr` identifies this document.
    pub fn ident(&self) -> Ident {
        self.ident
    }

    fn page_count_of(&self) -> PyResult<usize> {
        Ok(read(&self.handle()?)?.page_count())
    }
}

/// `open(filename=None, stream=None, filetype=None)` and `Document(...)`.
pub fn open_any(
    py: Python<'_>,
    filename: Option<&Bound<'_, PyAny>>,
    stream: Option<&Bound<'_, PyAny>>,
    filetype: Option<&str>,
) -> PyResult<Document> {
    let filename = filename.filter(|f| !f.is_none());
    let stream = stream.filter(|s| !s.is_none());
    if let Some(f) = filename {
        if f.is_instance_of::<PyBytes>() || f.is_instance_of::<pyo3::types::PyByteArray>() {
            let ty = f.get_type().repr()?;
            return Err(PyTypeError::new_err(format!(
                "bad filename: type(filename)={ty} filename={}.",
                f.repr()?
            )));
        }
    }
    let src = match (filename, stream) {
        (None, None) => source::empty(),
        (f, Some(s)) => {
            let hint = match (filetype, f) {
                (Some(t), _) => Some(t.to_owned()),
                (None, Some(f)) => Some(f.extract::<String>()?),
                (None, None) => None,
            };
            source::check_filetype(hint.as_deref())?;
            source::from_stream(py, s)?
        }
        (Some(f), None) => {
            source::check_filetype(filetype)?;
            source::from_path(py, f)?
        }
    };
    Document::from_source(py, src)
}

#[pymethods]
impl Document {
    #[new]
    #[pyo3(signature = (filename=None, stream=None, filetype=None))]
    fn new(
        py: Python<'_>,
        filename: Option<&Bound<'_, PyAny>>,
        stream: Option<&Bound<'_, PyAny>>,
        filetype: Option<&str>,
    ) -> PyResult<Self> {
        open_any(py, filename, stream, filetype)
    }

    #[getter]
    fn page_count(&self) -> PyResult<usize> {
        self.page_count_of()
    }

    fn __len__(&self) -> PyResult<usize> {
        self.page_count_of()
    }

    fn __getitem__(slf: &Bound<'_, Self>, i: &Bound<'_, PyAny>) -> PyResult<Page> {
        let Ok(i) = i.extract::<i64>() else {
            return Err(PyAssertionError::new_err(format!(
                "Invalid item number: i={}.",
                i.repr()?
            )));
        };
        let n = slf.get().page_count_of()? as i64;
        let j = if i < 0 { i + n } else { i };
        if !(0..n).contains(&j) {
            return Err(PyIndexError::new_err(format!("page {i} not in document")));
        }
        Page::load(slf, j as usize)
    }

    #[pyo3(signature = (page_id=0))]
    fn load_page(slf: &Bound<'_, Self>, page_id: i64) -> PyResult<Page> {
        let n = slf.get().page_count_of()? as i64;
        let j = if page_id < 0 { page_id + n } else { page_id };
        if !(0..n).contains(&j) {
            return Err(PyValueError::new_err("page not in document"));
        }
        Page::load(slf, j as usize)
    }

    fn __iter__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        let n = slf.get().page_count_of()?;
        let pages = (0..n)
            .map(|i| Page::load(slf, i))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(slf.py(), pages)?.try_iter()?.into_any())
    }

    #[getter]
    fn metadata<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyDict>>> {
        let h = self.handle()?;
        let m = read(&h)?.metadata();
        m.map(|m| metadata_dict(py, &m)).transpose()
    }

    #[pyo3(signature = (simple=true))]
    fn get_toc<'py>(&self, py: Python<'py>, simple: bool) -> PyResult<Bound<'py, PyList>> {
        let h = self.handle()?;
        let doc = read(&h)?;
        toc_list(py, &doc, simple)
    }

    #[getter]
    fn is_encrypted(&self) -> PyResult<bool> {
        Ok(read(&self.handle()?)?.is_encrypted())
    }

    #[getter]
    fn needs_pass(&self) -> PyResult<i32> {
        Ok(i32::from(read(&self.handle()?)?.needs_pass()))
    }

    fn authenticate(&self, py: Python<'_>, password: &str) -> PyResult<i32> {
        let h = self.handle()?;
        let pw = password.to_owned();
        py.detach(move || h.write().map(|mut d| d.authenticate(&pw)).map_err(|_| ()))
            .map_err(|_| PyRuntimeError::new_err("leafmark document lock poisoned"))
    }

    #[getter]
    fn is_pdf(&self) -> bool {
        true
    }

    #[getter]
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    #[getter]
    fn is_closed(&self) -> PyResult<bool> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("leafmark document lock poisoned"))?
            .is_none())
    }

    fn close(&self) -> PyResult<()> {
        *self
            .inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("leafmark document lock poisoned"))? = None;
        Ok(())
    }

    fn __enter__(slf: Bound<'_, Self>) -> Bound<'_, Self> {
        slf
    }

    #[pyo3(signature = (*_args))]
    fn __exit__(&self, _args: &Bound<'_, pyo3::types::PyTuple>) -> PyResult<()> {
        self.close()
    }

    /// The document's bytes as opened (leafmark does not rewrite PDFs).
    fn tobytes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        self.handle()?;
        Ok(PyBytes::new(py, &self.data))
    }

    #[pyo3(signature = (option="text", *, flags=None, sort=false, threads=None))]
    fn get_text_pages<'py>(
        slf: &Bound<'py, Self>,
        option: &str,
        flags: Option<u32>,
        sort: bool,
        threads: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyList>> {
        crate::gettext::all_pages(slf, option, flags, sort, threads)
    }

    fn __repr__(&self) -> String {
        self.ident.document_repr(self.name.as_deref())
    }
}
