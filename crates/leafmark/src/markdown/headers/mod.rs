//! Header levels (spec 02 A1). A line's level is decided by its first span (A1.5) through a
//! [`HeaderSource`]: the document-wide size scan, the outline, or a caller's hook.

mod identify;
mod toc;

pub use crate::doc::TocEntry;
pub use identify::{IdentifyHeaders, SizeHistogram};
pub use toc::TocHeaders;

use crate::geom::Rect;
use crate::stext::model::{Span, TextPage};

/// A read-only view of one span, as handed to a [`HeaderSource`].
#[derive(Debug, Clone, Copy)]
pub struct SpanRef<'a> {
    /// The page holding the span.
    pub page: &'a TextPage,
    /// 0-based page number.
    pub page_number: u32,
    /// Index into [`TextPage::spans`].
    pub index: u32,
}

impl<'a> SpanRef<'a> {
    /// The span record.
    pub fn span(&self) -> &'a Span {
        &self.page.spans[self.index as usize]
    }

    /// The span's characters as extracted.
    pub fn chars(&self) -> impl Iterator<Item = char> + 'a {
        let s = self.span();
        self.page.chars[s.chars.start as usize..s.chars.end as usize]
            .iter()
            .map(|c| c.c)
    }

    /// Effective font size.
    pub fn size(&self) -> f32 {
        self.span().size
    }

    /// Span bounding box (unrotated page space).
    pub fn bbox(&self) -> Rect {
        self.span().bbox
    }
}

/// Decides the header level of a line from its first span: 0 = body text, 1..=6 = `#`…`######`.
pub trait HeaderSource {
    /// The level for this span.
    fn header_level(&self, span: SpanRef<'_>) -> u8;
}

/// `hdr_info=False`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoHeaders;

impl HeaderSource for NoHeaders {
    fn header_level(&self, _span: SpanRef<'_>) -> u8 {
        0
    }
}

/// The Markdown prefix for a level (`""`, `"# "`, … `"###### "`).
pub fn prefix(level: u8) -> &'static str {
    const P: [&str; 7] = ["", "# ", "## ", "### ", "#### ", "##### ", "###### "];
    P[usize::from(level.min(6))]
}
