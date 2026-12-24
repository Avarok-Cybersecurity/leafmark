//! `get_text("text")` and `get_text("blocks")` (spec 03 §6.2–6.3).

use alloc::string::String;
use alloc::vec::Vec;

use super::model::{BlockKind, Line, TextPage};
use crate::geom::Rect;

/// One `blocks` tuple: bbox, text, block number, type (0 text, 1 image).
#[derive(Debug, Clone, PartialEq)]
pub struct BlockTuple {
    /// Block box.
    pub bbox: Rect,
    /// Lines, each ending in `\n` (image blocks: the `<image: …>` line).
    pub text: String,
    /// Number in the unsorted list.
    pub number: u32,
    /// 0 text, 1 image.
    pub kind: u8,
}

pub(super) fn line_text(page: &TextPage, l: &Line, out: &mut String) {
    for s in &page.spans[l.spans.start as usize..l.spans.end as usize] {
        out.extend(
            page.chars[s.chars.start as usize..s.chars.end as usize]
                .iter()
                .map(|c| c.c),
        );
    }
}

/// Appends one block's lines; with `dehyphenate`, a trailing `-` joins the next line. Without
/// `empty_lines_end`, a line whose box is empty gets no newline (`blocks`, measured).
fn block_text(
    page: &TextPage,
    lines: &[Line],
    dehyphenate: bool,
    empty_lines_end: bool,
    out: &mut String,
) {
    for l in lines {
        let start = out.len();
        line_text(page, l, out);
        if dehyphenate && out.len() > start && out.ends_with('-') {
            out.pop();
            continue;
        }
        // A line already ending in a newline (or a NUL) gets no second one (measured).
        let ended = out.len() > start && out.ends_with(['\n', '\0']);
        if !ended && (empty_lines_end || !l.bbox.is_empty()) {
            out.push('\n');
        }
    }
}

/// The `text` output: every line ends with `\n`, blocks in content order (or `sort`ed).
pub fn text(page: &TextPage, dehyphenate: bool, sort: bool) -> String {
    if sort {
        return super::words::sorted_text(page);
    }
    let mut out = String::new();
    for b in &page.blocks {
        if let BlockKind::Text(r) = &b.kind {
            block_text(
                page,
                &page.lines[r.start as usize..r.end as usize],
                dehyphenate,
                true,
                &mut out,
            );
        }
    }
    out
}

/// The `blocks` output.
pub fn blocks(page: &TextPage, dehyphenate: bool, sort: bool) -> Vec<BlockTuple> {
    let mut v: Vec<BlockTuple> = page
        .blocks
        .iter()
        .map(|b| {
            let mut text = String::new();
            let kind = match &b.kind {
                BlockKind::Text(r) => {
                    block_text(
                        page,
                        &page.lines[r.start as usize..r.end as usize],
                        dehyphenate,
                        false,
                        &mut text,
                    );
                    0
                }
                BlockKind::Image(i) => {
                    text = alloc::format!(
                        "<image: {}, width: {}, height: {}, bpc: {}>\n",
                        i.cs_name,
                        i.width,
                        i.height,
                        i.bpc
                    );
                    1
                }
            };
            BlockTuple {
                bbox: b.bbox,
                text,
                number: b.number,
                kind,
            }
        })
        .collect();
    if sort {
        v.sort_by(|a, b| {
            a.bbox
                .y1
                .total_cmp(&b.bbox.y1)
                .then(a.bbox.x0.total_cmp(&b.bbox.x0))
        });
    }
    v
}
