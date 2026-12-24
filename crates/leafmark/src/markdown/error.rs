//! Errors of the Markdown layer. The Python binding maps them to the target's exception types.

use core::fmt;

/// A failed `to_markdown` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A requested page does not exist (`IndexError('page 5 not in document')`).
    PageNotInDocument(i64),
    /// An option value outside its documented domain (`ValueError`).
    InvalidOption(&'static str),
    /// A feature that needs a later phase (image rendering).
    Unsupported(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PageNotInDocument(p) => write!(f, "page {p} not in document"),
            Self::InvalidOption(m) => write!(f, "invalid option: {m}"),
            Self::Unsupported(m) => write!(f, "unsupported: {m}"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for Error {}
