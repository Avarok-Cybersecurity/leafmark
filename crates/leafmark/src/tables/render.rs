//! Table rendering: GitHub pipe table without padding (A6.2, no escaping A6.7) and the
//! single-line HTML form (A6.9).

use alloc::string::{String, ToString};

use super::{Table, NO_CELL};

fn push_row<'a>(out: &mut String, cells: impl Iterator<Item = &'a str>) {
    out.push('|');
    for c in cells {
        out.push_str(c);
        out.push('|');
    }
    out.push('\n');
}

/// The pipe table: header names, `|---|` per column, then the body rows. With an internal
/// header the first grid row is the header; with an external one every grid row is body.
pub fn to_markdown(t: &Table, out: &mut String) {
    push_row(out, t.header.names.iter().map(String::as_str));
    out.push('|');
    for _ in 0..t.header.names.len() {
        out.push_str("---|");
    }
    out.push('\n');
    let skip = usize::from(!t.header.external);
    for row in t.matrix.iter().skip(skip) {
        push_row(out, row.iter().map(String::as_str));
    }
}

/// `<table><tr><th>…</th></tr><tr><td>…</td></tr></table>` on one line (no newline). The first
/// grid row is the header; a header row with a spanning cell makes the next row a header too.
/// A spanning cell is written once with `colspan`.
pub fn to_html(t: &Table, out: &mut String) {
    let cols = t.grid.col_count();
    out.push_str("<table>");
    let mut header_rows = 1;
    for (r, row) in t.matrix.iter().enumerate() {
        let tag = if r < header_rows { "th" } else { "td" };
        out.push_str("<tr>");
        let mut c = 0;
        let mut spans_cols = false;
        while c < cols {
            let k = t.cover[r * cols + c];
            let span = if k == NO_CELL {
                1
            } else {
                t.grid.cells[k as usize].cols as usize
            };
            let span = span.min(cols - c).max(1);
            out.push('<');
            out.push_str(tag);
            if span > 1 {
                spans_cols = true;
                out.push_str(" colspan=\"");
                out.push_str(&span.to_string());
                out.push('"');
            }
            out.push('>');
            out.push_str(&row[c]);
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
            c += span;
        }
        out.push_str("</tr>");
        if r == 0 && spans_cols {
            header_rows = 2;
        }
    }
    out.push_str("</table>");
}
