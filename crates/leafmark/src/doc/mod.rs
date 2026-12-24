//! The document: opening, passwords, page access, metadata, outline and per-page extraction.

mod crypt;
mod dest;
mod extract;
mod links;
mod md5;
mod meta;
mod page;
mod rev6;
mod structure;
mod toc;
mod trailer;

use alloc::string::String;
use alloc::sync::Arc;

use hayro_syntax::{LoadPdfError, Pdf};

pub use crypt::EncryptionInfo;
pub use extract::PageContent;
pub use meta::Metadata;
pub use page::PageGeom;
pub use toc::{TocDest, TocEntry};

use crate::error::Error;
use crate::font::FontCache;
use structure::ParentCache;

struct Bytes(Arc<[u8]>);

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// An open PDF document.
pub struct Document {
    data: Arc<[u8]>,
    pdf: Option<Pdf>,
    fonts: FontCache,
    /// Parsed `/ParentTree` nodes, filled as pages look keys up.
    parent_tree: ParentCache,
    encryption: Option<EncryptionInfo>,
    /// Result of the last successful authentication (1 = none needed).
    auth: i32,
    version: String,
}

fn open_pdf(data: &Arc<[u8]>, password: &str) -> Result<Pdf, LoadPdfError> {
    #[cfg(feature = "std")]
    let shared = Arc::new(Bytes(data.clone()));
    #[cfg(not(feature = "std"))]
    let shared = alloc::rc::Rc::new(Bytes(data.clone()));
    Pdf::new_with_password(shared, password)
}

fn header_version(data: &[u8]) -> Option<String> {
    let head = &data[..data.len().min(1024)];
    let p = head.windows(5).position(|w| w == b"%PDF-")?;
    let v: String = head[p + 5..]
        .iter()
        .take_while(|c| c.is_ascii_digit() || **c == b'.')
        .map(|&c| c as char)
        .collect();
    Some(if v.is_empty() { String::from("1.0") } else { v })
}

impl Document {
    /// Opens a document, trying the empty user password (spec 03 §2).
    pub fn from_bytes(data: Arc<[u8]>) -> Result<Self, Error> {
        Self::open(data, "")
    }

    /// Opens a document and authenticates with `password`; a wrong password leaves it locked.
    pub fn from_bytes_with_password(data: Arc<[u8]>, password: &str) -> Result<Self, Error> {
        let mut d = Self::open(data, "")?;
        if d.pdf.is_none() {
            d.authenticate(password);
        }
        Ok(d)
    }

    fn open(data: Arc<[u8]>, password: &str) -> Result<Self, Error> {
        if data.is_empty() {
            return Err(Error::EmptyInput);
        }
        let version = header_version(&data).ok_or(Error::NotPdf)?;
        let mut encryption = EncryptionInfo::read(&data);
        let (pdf, auth) = match open_pdf(&data, password) {
            Ok(p) => (Some(p), if encryption.is_some() { 2 } else { 1 }),
            Err(LoadPdfError::Decryption(hayro_syntax::DecryptionError::PasswordProtected)) => {
                (None, 0)
            }
            Err(LoadPdfError::Decryption(_)) => return Err(Error::UnsupportedEncryption),
            Err(LoadPdfError::Invalid) => return Err(Error::NotPdf),
        };
        if let (Some(e), true) = (encryption.as_mut(), pdf.is_some()) {
            e.empty_user = true;
        }
        Ok(Self {
            data,
            pdf,
            fonts: FontCache::default(),
            parent_tree: ParentCache::default(),
            encryption,
            auth,
            version,
        })
    }

    /// `needs_pass`: whether a password was required to open the document (stays true).
    pub fn needs_pass(&self) -> bool {
        self.encryption.as_ref().is_some_and(|e| !e.empty_user)
    }

    /// `is_encrypted`: true while a password is still required.
    pub fn is_encrypted(&self) -> bool {
        self.pdf.is_none()
    }

    /// `authenticate(pw)`: 0 wrong, 1 not encrypted, 2 user, 4 owner, 6 both (spec 03 §2).
    pub fn authenticate(&mut self, password: &str) -> i32 {
        let Some(enc) = self.encryption.clone() else {
            return 1;
        };
        let (pdf, code) = if enc.revision >= 5 {
            let (user, owner) = rev6::check(enc.revision, enc.owner(), enc.user(), password);
            let code = 2 * i32::from(user) + 4 * i32::from(owner);
            let pdf = if code == 0 {
                None
            } else {
                open_pdf(&self.data, password).ok()
            };
            (pdf, code)
        } else {
            // The syntax layer opens with either password, so the owner password is recognised
            // by the user password it decrypts to (Algorithm 7), which also says whether it is
            // the user password too.
            let derived = crypt::owner_to_user(&self.data, &enc, password);
            let owner = derived
                .as_deref()
                .and_then(|u| open_pdf(&self.data, u).ok());
            match owner {
                Some(pdf) => (
                    Some(pdf),
                    4 + 2 * i32::from(derived.as_deref() == Some(password)),
                ),
                None => {
                    let user = open_pdf(&self.data, password).ok();
                    let code = 2 * i32::from(user.is_some());
                    (user, code)
                }
            }
        };
        let Some(pdf) = pdf else { return 0 };
        self.pdf = Some(pdf);
        self.parent_tree = ParentCache::default();
        self.auth = code;
        code
    }

    /// The syntax-level document, or `Error::Encrypted` while locked.
    pub(crate) fn pdf(&self) -> Result<&Pdf, Error> {
        self.pdf.as_ref().ok_or(Error::Encrypted)
    }

    /// Number of pages (a best-effort count while locked).
    pub fn page_count(&self) -> usize {
        match &self.pdf {
            Some(p) => p.pages().len(),
            None => crypt::count_page_objects(&self.data),
        }
    }

    /// The header version, e.g. `1.7`.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Encryption details, `None` for unencrypted documents.
    pub fn encryption(&self) -> Option<&EncryptionInfo> {
        self.encryption.as_ref()
    }

    /// Geometry of page `index`.
    pub fn page_geom(&self, index: usize) -> Result<PageGeom, Error> {
        let pages = self.pdf()?.pages();
        let p = pages.get(index).ok_or(Error::PageOutOfRange {
            index,
            count: pages.len(),
        })?;
        Ok(PageGeom::of(p))
    }
}
