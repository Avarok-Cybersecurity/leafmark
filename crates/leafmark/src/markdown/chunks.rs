//! `page_chunks=True` results (spec 01 §5.1) as Rust types the binding converts, and the
//! `extract_words` word list (in Markdown output order).

use alloc::string::String;
use alloc::vec::Vec;

use super::headers::TocEntry;
use super::lines::{PageLines, JOIN, SPACE};
use crate::geom::Rect;
use crate::stext::model::{ImageInfo, TextPage};

/// A `tables` entry: `{"bbox", "rows", "columns"}`.
#[derive(Debug, Clone, PartialEq)]
pub struct TableInfo {
    /// Table box (unrotated page space).
    pub bbox: Rect,
    /// Row count including the header row.
    pub rows: usize,
    /// Column count.
    pub columns: usize,
}

/// A `words` tuple `(x0, y0, x1, y1, word, block_no, line_no, word_no)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    /// Union of the word's character boxes.
    pub bbox: Rect,
    /// The word.
    pub text: String,
    /// MuPDF block number.
    pub block_no: u32,
    /// Line number within the block.
    pub line_no: u32,
    /// Word number within the line.
    pub word_no: u32,
}

/// One page of `page_chunks` output; the binding adds `metadata` (document metadata plus
/// `file_path`, `page_count`) from the document.
#[derive(Debug, Clone, PartialEq)]
pub struct PageChunk {
    /// `metadata["page"]`: 1-based page number.
    pub page: u32,
    /// `toc_items`: outline entries pointing at this page.
    pub toc_items: Vec<TocEntry>,
    /// `tables`.
    pub tables: Vec<TableInfo>,
    /// `images`: the page's image records.
    pub images: Vec<ImageInfo>,
    /// `graphics`: clusters of vector graphics treated as pictures.
    pub graphics: Vec<Rect>,
    /// `text`: the page's Markdown.
    pub text: String,
    /// `words`: empty unless `extract_words`.
    pub words: Vec<Word>,
}

/// A2.6: the `page_separators` text appended after a page (0-based page number).
pub fn page_separator(page: u32, out: &mut String) {
    out.push_str("\n\n--- end of page=");
    out.push_str(&alloc::string::ToString::to_string(&page));
    out.push_str(" ---\n\n");
}

/// Words of the emitted lines, in output order.
pub fn words(page: &TextPage, lines: &PageLines, emitted: &[u32]) -> Vec<Word> {
    let mut out = Vec::new();
    for &li in emitted {
        let line = &lines.lines[li as usize];
        let block_no = line.block;
        let mut word_no = 0;
        let mut cur: Option<Word> = None;
        let flush = |cur: &mut Option<Word>, out: &mut Vec<Word>| {
            if let Some(w) = cur.take() {
                out.push(w);
            }
        };
        for p in &lines.pieces[line.pieces.start as usize..line.pieces.end as usize] {
            if p.span == SPACE {
                flush(&mut cur, &mut out);
                continue;
            }
            if p.span >= JOIN {
                continue;
            }
            for ch in &page.chars[p.start as usize..p.end as usize] {
                if ch.c.is_whitespace() {
                    flush(&mut cur, &mut out);
                    continue;
                }
                let w = cur.get_or_insert_with(|| {
                    word_no += 1;
                    Word {
                        bbox: ch.bbox,
                        text: String::new(),
                        block_no,
                        line_no: line.line_no,
                        word_no: word_no - 1,
                    }
                });
                w.bbox = w.bbox.union(&ch.bbox);
                w.text.push(ch.c);
            }
        }
        flush(&mut cur, &mut out);
    }
    out
}
