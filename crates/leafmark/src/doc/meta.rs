//! `Document.metadata` (spec 03 §3): the Info dictionary's strings, dates passed through raw.

use alloc::format;
use alloc::string::String;

use hayro_syntax::object::{Dict, Name, Object};

use super::trailer::{trailer_ref, trailers};
use super::Document;
use crate::text_string::decode_text_string;

/// PyMuPDF's metadata keys, in its order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Metadata {
    /// `'PDF ' + header version`.
    pub format: String,
    /// `title`.
    pub title: String,
    /// `author`.
    pub author: String,
    /// `subject`.
    pub subject: String,
    /// `keywords`.
    pub keywords: String,
    /// `creator`.
    pub creator: String,
    /// `producer`.
    pub producer: String,
    /// `creationDate`, raw.
    pub creation_date: String,
    /// `modDate`, raw.
    pub mod_date: String,
    /// `trapped`.
    pub trapped: String,
    /// `encryption`: `None` when not encrypted.
    pub encryption: Option<String>,
}

fn text(d: &Dict<'_>, key: &[u8]) -> String {
    match d.get::<Object<'_>>(key) {
        Some(Object::String(s)) => decode_text_string(s.as_bytes()),
        Some(Object::Name(n)) => String::from(n.as_str()),
        _ => String::new(),
    }
}

impl Document {
    /// `metadata`; `None` while the document is locked.
    pub fn metadata(&self) -> Option<Metadata> {
        let pdf = self.pdf.as_ref()?;
        let info = match trailer_ref(&self.data, b"Info") {
            Some(r) => pdf.xref().get::<Dict<'_>>(r.into()),
            None => trailers(&self.data)
                .iter()
                .find_map(|t| t.get::<Dict<'_>>(b"Info")),
        };
        let mut m = Metadata {
            format: format!("PDF {}", self.version),
            ..Metadata::default()
        };
        if let Some(d) = info {
            m.title = text(&d, b"Title");
            m.author = text(&d, b"Author");
            m.subject = text(&d, b"Subject");
            m.keywords = text(&d, b"Keywords");
            m.creator = text(&d, b"Creator");
            m.producer = text(&d, b"Producer");
            m.creation_date = text(&d, b"CreationDate");
            m.mod_date = text(&d, b"ModDate");
            m.trapped = text(&d, b"Trapped");
        }
        let _ = Name::new_unescaped;
        m.encryption = self.encryption.as_ref().map(|e| e.describe());
        Some(m)
    }
}
