//! `TocHeaders` (spec 01 §4, 02 A1.10): a span whose text matches an outline title on its page
//! gets that entry's level. No outline → no headers.

use alloc::string::String;
use alloc::vec::Vec;

use super::{HeaderSource, SpanRef};

/// One `get_toc()` entry: `[lvl, title, page]` with a 1-based page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    /// Outline level, 1-based.
    pub level: u8,
    /// Title text.
    pub title: String,
    /// 1-based target page (0 or negative when the entry has no page).
    pub page: i64,
}

/// Header levels from the outline.
#[derive(Debug, Clone, Default)]
pub struct TocHeaders {
    /// `(0-based page, normalised title, level)`.
    entries: Vec<(u32, String, u8)>,
}

impl TocHeaders {
    /// Build from the document outline.
    pub fn new(toc: &[TocEntry]) -> Self {
        let entries = toc
            .iter()
            .filter(|e| e.page >= 1)
            .map(|e| {
                (
                    (e.page - 1) as u32,
                    normalise(e.title.chars()),
                    e.level.clamp(1, 6),
                )
            })
            .collect();
        Self { entries }
    }
}

/// The comparison form: whitespace runs collapsed to one space, trimmed. Open choice: exact,
/// case-sensitive match after this normalisation (see the design note).
fn normalise(chars: impl Iterator<Item = char>) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for c in chars {
        if c.is_whitespace() {
            pending_space = !out.is_empty();
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(c);
        }
    }
    out
}

impl HeaderSource for TocHeaders {
    fn header_level(&self, span: SpanRef<'_>) -> u8 {
        let text = normalise(span.chars());
        if text.is_empty() {
            return 0;
        }
        self.entries
            .iter()
            .find(|(p, t, _)| *p == span.page_number && *t == text)
            .map_or(0, |&(_, _, l)| l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalise_collapses_and_trims() {
        assert_eq!(
            normalise("  Intro \u{a0} duction ".chars()),
            "Intro duction"
        );
    }
}
