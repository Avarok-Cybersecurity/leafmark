//! leafmark: pure-Rust PDF text and Markdown extraction, compatible with pymupdf4llm's
//! `to_markdown` and PyMuPDF's text-extraction API. See `docs/DESIGN.md`.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

pub mod geom;
pub mod markdown;
pub mod stext;
pub mod tables;
pub mod vector;
