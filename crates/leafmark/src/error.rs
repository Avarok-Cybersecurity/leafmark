//! Errors of the core (spec 03 §1–2). Bindings map them to the target's exception types.

use alloc::string::String;
use core::fmt;

/// Every failure the core reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Zero-length input.
    EmptyInput,
    /// Not a PDF, or damaged beyond repair.
    NotPdf,
    /// The document still needs a password.
    Encrypted,
    /// The document uses an encryption scheme leafmark does not implement.
    UnsupportedEncryption,
    /// Page index out of range.
    PageOutOfRange {
        /// The index asked for.
        index: usize,
        /// The page count.
        count: usize,
    },
    /// A malformed structure that could not be skipped.
    Damaged(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::EmptyInput => f.write_str("Cannot open empty stream."),
            Error::NotPdf => f.write_str("Failed to open stream"),
            Error::Encrypted => f.write_str("document closed or encrypted"),
            Error::UnsupportedEncryption => f.write_str("unsupported encryption"),
            Error::PageOutOfRange { .. } => f.write_str("page not in document"),
            Error::Damaged(m) => write!(f, "damaged document: {m}"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for Error {}
