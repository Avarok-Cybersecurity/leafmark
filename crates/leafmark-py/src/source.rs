//! Where document bytes come from: a path, `stream=` bytes, or nothing (a new empty PDF). All
//! file I/O of the package happens here (SBIO); the core only ever sees a byte slice.

use std::path::Path;
use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyAny, PyBytes};

use crate::errors::{open_error, py_repr, FileDataError, FileNotFoundError, Origin};

/// Bytes plus what PyMuPDF reports about their origin.
pub struct Source {
    /// The whole file.
    pub data: Arc<[u8]>,
    /// `Document.name`: the path as given, `None` for streams.
    pub name: Option<String>,
    /// For the opening errors' wording.
    pub origin: Origin,
}

impl Source {
    /// Opens the bytes as a PDF, mapping failures to PyMuPDF's exceptions.
    pub fn open(&self, py: Python<'_>) -> PyResult<leafmark::Document> {
        let data = Arc::clone(&self.data);
        py.detach(|| leafmark::Document::from_bytes(data))
            .map_err(|e| open_error(py, &e, &self.origin))
    }
}

/// Reads `filename` (a `str` or `os.PathLike`).
pub fn from_path(py: Python<'_>, filename: &Bound<'_, PyAny>) -> PyResult<Source> {
    let os = py.import("os")?;
    let name: String = os.call_method1("fspath", (filename,))?.extract()?;
    let path = Path::new(&name);
    if !path.exists() {
        return Err(FileNotFoundError::new_err(format!(
            "no such file: {}",
            py_repr(py, &name)
        )));
    }
    if !path.is_file() {
        return Err(FileDataError::new_err(format!(
            "{} is no file",
            py_repr(py, &name)
        )));
    }
    let owned = path.to_path_buf();
    let data = py.detach(|| std::fs::read(owned))?;
    let ext = path
        .extension()
        .map_or_else(|| "pdf".to_owned(), |e| e.to_string_lossy().to_lowercase());
    Ok(Source {
        data: Arc::from(data),
        origin: Origin::File {
            name: name.clone(),
            ext,
        },
        name: Some(name),
    })
}

/// Reads `stream=`: any bytes-like object, or a file-like object with `read()`.
pub fn from_stream(py: Python<'_>, stream: &Bound<'_, PyAny>) -> PyResult<Source> {
    let bytes = if stream.hasattr("read")? {
        stream.call_method0("read")?
    } else {
        stream.clone()
    };
    let bytes = match bytes.cast::<PyBytes>() {
        Ok(b) => b.clone(),
        Err(_) => py.get_type::<PyBytes>().call1((bytes,))?.cast_into()?,
    };
    Ok(Source {
        data: Arc::from(bytes.as_bytes()),
        name: None,
        origin: Origin::Stream,
    })
}

/// `open()` with no arguments: a new PDF without pages.
pub fn empty() -> Source {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let xref = out.len();
    out.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len() + 1
    ));
    for o in offsets {
        out.push_str(&format!("{o:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    ));
    Source {
        data: Arc::from(out.into_bytes()),
        name: None,
        origin: Origin::Stream,
    }
}

/// `filetype=`: leafmark opens PDF only.
pub fn check_filetype(filetype: Option<&str>) -> PyResult<()> {
    match filetype.map(str::to_ascii_lowercase).as_deref() {
        None | Some("pdf") | Some(".pdf") | Some("application/pdf") => Ok(()),
        Some(other) => Err(FileDataError::new_err(format!(
            "leafmark opens PDF documents only, not filetype '{other}'"
        ))),
    }
}
