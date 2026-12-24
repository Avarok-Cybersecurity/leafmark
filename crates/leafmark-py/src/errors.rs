//! PyMuPDF's exception classes (spec 03 §1: all derive from `RuntimeError`, `EmptyFileError`
//! from `FileDataError`) and the mapping of core errors to Python exceptions with the target's
//! exact messages.

use leafmark::convert::ConvertError;
use leafmark::markdown;
use pyo3::exceptions::{PyIndexError, PyNotImplementedError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;

pyo3::create_exception!(
    leafmark,
    FileNotFoundError,
    PyRuntimeError,
    "A path that does not exist (not a subclass of the builtin FileNotFoundError, as in PyMuPDF)."
);
pyo3::create_exception!(
    leafmark,
    FileDataError,
    PyRuntimeError,
    "Input that is not a readable PDF."
);
pyo3::create_exception!(
    leafmark,
    EmptyFileError,
    FileDataError,
    "A zero-length file or stream."
);

/// Message of every page access on a locked or closed document.
pub const CLOSED_OR_ENCRYPTED: &str = "document closed or encrypted";
/// Message of every access to a closed document.
pub const CLOSED: &str = "document closed";

/// Where the bytes came from, for the opening errors' wording.
#[derive(Debug, Clone)]
pub enum Origin {
    /// `stream=` bytes.
    Stream,
    /// A file: its name as given and its extension (`pdf` when it has none).
    File { name: String, ext: String },
}

/// Opening errors (spec 03 §1).
pub fn open_error(py: Python<'_>, e: &leafmark::Error, origin: &Origin) -> PyErr {
    use leafmark::Error as E;
    match (e, origin) {
        (E::EmptyInput, Origin::Stream) => EmptyFileError::new_err("Cannot open empty stream."),
        (E::EmptyInput, Origin::File { name, .. }) => EmptyFileError::new_err(format!(
            "Cannot open empty file: filename={}.",
            py_repr(py, name)
        )),
        (E::NotPdf, Origin::Stream) => FileDataError::new_err("Failed to open stream"),
        (E::NotPdf, Origin::File { name, ext }) => FileDataError::new_err(format!(
            "Failed to open file {} as type {ext}.",
            py_repr(py, name)
        )),
        (other, _) => FileDataError::new_err(other.to_string()),
    }
}

/// Errors after opening: page access and extraction.
pub fn doc_error(e: &leafmark::Error) -> PyErr {
    use leafmark::Error as E;
    match e {
        E::Encrypted => PyValueError::new_err(CLOSED_OR_ENCRYPTED),
        E::PageOutOfRange { .. } => PyValueError::new_err("page not in document"),
        other => FileDataError::new_err(other.to_string()),
    }
}

/// Errors of the Markdown layer: `IndexError` for pages, `ValueError` for option values,
/// `NotImplementedError` for what needs page rendering (phase 2).
pub fn markdown_error(e: &markdown::Error) -> PyErr {
    match e {
        markdown::Error::PageNotInDocument(_) => PyIndexError::new_err(e.to_string()),
        markdown::Error::InvalidOption(m) => PyValueError::new_err(*m),
        markdown::Error::Unsupported(m) => PyNotImplementedError::new_err(format!(
            "{m}, which leafmark adds in phase 2; leave write_images and embed_images False"
        )),
    }
}

/// Any conversion error.
pub fn convert_error(e: &ConvertError) -> PyErr {
    match e {
        ConvertError::Document(d) => doc_error(d),
        ConvertError::Markdown(m) => markdown_error(m),
    }
}

/// Python's `repr` of a string, as PyMuPDF's messages print file names.
pub fn py_repr(py: Python<'_>, s: &str) -> String {
    pyo3::types::PyString::new(py, s)
        .repr()
        .map_or_else(|_| format!("'{s}'"), |r| r.to_string())
}

/// Registers the exception classes on the module.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("FileNotFoundError", py.get_type::<FileNotFoundError>())?;
    m.add("FileDataError", py.get_type::<FileDataError>())?;
    m.add("EmptyFileError", py.get_type::<EmptyFileError>())?;
    Ok(())
}
