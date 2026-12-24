//! The blank-line counts, isolated so they can be calibrated against the reference corpus
//! (spec 02 Part C). Counts are "the output ends with at least n newlines" unless noted.

use crate::geom::Rect;

/// A2.5: each column region ends with its last line plus one blank line.
pub const REGION_END: usize = 2;
/// A2.5: the page adds one more newline after its last region (appended).
pub const PAGE_END: &str = "\n";
/// A6.8: a table is preceded by a blank line.
pub const BEFORE_TABLE: usize = 2;
/// A6.8: after the last table row (appended): `|…|⏎⏎⏎⏎next`.
pub const AFTER_TABLE: &str = "\n\n\n";
/// A4.3: a bullet item is preceded by a blank line.
pub const BEFORE_BULLET: usize = 2;

/// Observed black-box (a one-block probe and the corpus `[16], ByteNet`): a body line starting
/// with `[` is preceded by a blank line even inside a block; `(`, `{`, `<` are not.
pub fn opens_bracket_paragraph(first_char: Option<char>) -> bool {
    first_char == Some('[')
}

/// A10.2: `(pad, append)` between regions: a column change gives `⏎⏎⏎⏎`, a region stacked
/// below the previous one `⏎⏎⏎`.
pub fn between_regions(column_change: bool) -> (usize, &'static str) {
    if column_change {
        (2, "\n\n")
    } else {
        (3, "")
    }
}

/// A2.4: the gap from the previous line exceeds half the new line's height.
pub fn large_gap(prev_bottom: f32, line: &Rect) -> bool {
    line.y0 - prev_bottom > 0.5 * line.height()
}

/// A1.8, A2.3, A2.4: before a body line. `after_header` covers a header or a closed fence
/// just before; `large_gap` (between blocks only) is honoured once body text was emitted in
/// the region.
pub fn body(after_header: bool, new_block: bool, large_gap: bool) -> usize {
    if large_gap && (new_block || after_header) {
        3
    } else if new_block || after_header {
        2
    } else {
        1
    }
}

/// A5.3: inside a fence a new block gives one empty line; gaps are otherwise ignored.
pub fn in_code(new_block: bool) -> usize {
    if new_block {
        2
    } else {
        1
    }
}

/// A5.1/A5.4: the closing fence follows the last line directly, or after a blank line when a
/// header ended up inside the fence.
pub fn before_fence_close(after_header: bool) -> usize {
    if after_header {
        2
    } else {
        1
    }
}
