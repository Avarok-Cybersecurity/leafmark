//! leafmark: pure-Rust PDF text and Markdown extraction, compatible with pymupdf4llm's
//! `to_markdown` and PyMuPDF's text-extraction API. See `docs/DESIGN.md`.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

#[cfg(feature = "std")]
pub mod api;
pub mod cache;
pub mod content;
#[cfg(feature = "std")]
pub mod convert;
pub mod doc;
pub mod error;
pub mod exec;
pub mod font;
pub mod geom;
pub mod interp;
pub mod markdown;
pub mod options;
#[cfg(feature = "parallel")]
pub mod pool;
pub mod stext;
pub mod tables;
pub mod text_string;
pub mod vector;

pub use doc::{Document, Metadata, PageContent, PageGeom, TocEntry};
pub use error::Error;
pub use exec::{Executor, Sequential};
pub use options::{flags, ExtractOptions, Mode};
