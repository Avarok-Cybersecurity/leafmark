//! How PyMuPDF names a document in `repr`: its name verbatim, and for memory documents and pages
//! a process-wide sequence number counted from 1 in opening order (measured, spec 03 §1).

use std::sync::atomic::{AtomicU64, Ordering};

static OPENED: AtomicU64 = AtomicU64::new(0);

/// One opened document's identity.
#[derive(Debug, Clone, Copy)]
pub struct Ident {
    number: u64,
    memory: bool,
}

impl Ident {
    /// The next number, for a document opened from a file or (`memory`) from bytes.
    pub fn next(memory: bool) -> Self {
        Self {
            number: OPENED.fetch_add(1, Ordering::Relaxed) + 1,
            memory,
        }
    }

    /// `Document('name')`, or `Document('None', <memory, doc# N>)` for bytes.
    pub fn document_repr(&self, name: Option<&str>) -> String {
        let name = name.unwrap_or("None");
        if self.memory {
            format!("Document('{name}', <memory, doc# {}>)", self.number)
        } else {
            format!("Document('{name}')")
        }
    }

    /// `page N of <name, doc# K>`, with `memory` in place of the name for bytes.
    pub fn page_repr(&self, page: usize, name: Option<&str>) -> String {
        let name = if self.memory {
            "memory"
        } else {
            name.unwrap_or("None")
        };
        format!("page {page} of <{name}, doc# {}>", self.number)
    }
}
