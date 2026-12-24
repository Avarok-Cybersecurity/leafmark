//! Page assembly: regions in order, items in order, lines with the blank-line rules of A1.7,
//! A1.8, A2.3–A2.5, A4.3, A5, A6.8 and A10.2. Spacing is expressed as "make the output end
//! with at least n newlines" ([`Writer::pad`]) plus a few literal appends the spec observed.

use alloc::string::String;
use alloc::vec::Vec;

use super::blank_lines as bl;
use super::classify::{Classifier, LineKind};
use super::columns::{is_column_change, Item, ItemKind};
use super::headers::prefix;
use super::inline::{render_line, InlineCtx};
use super::lines::{PageLines, Piece};
use super::normalize::push_normalized;
use super::options::TableOutput;
use crate::tables::{self, Table};

/// What was emitted last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
    Nothing,
    Header,
    Body,
    Code,
    Fence,
    Table,
}

/// Emission inputs.
pub struct Emitter<'a> {
    /// Inline renderer context.
    pub inline: InlineCtx<'a>,
    /// Line classifier.
    pub classify: Classifier<'a>,
    /// Output lines.
    pub lines: &'a PageLines,
    /// Line ranges of the column boxes.
    pub boxes: &'a [core::ops::Range<u32>],
    /// Tables of the page.
    pub tables: &'a [Table],
    /// `table_output`.
    pub table_output: TableOutput,
}

struct Writer<'o> {
    out: &'o mut String,
    scratch: String,
    raw: String,
    tmp: String,
    pieces: Vec<Piece>,
    in_code: bool,
    last: Last,
    level: u8,
    prev_block: Option<u32>,
    prev_bottom: f32,
    body_seen: bool,
    indent: usize,
    emitted: Vec<u32>,
}

impl Writer<'_> {
    /// Make the output end with at least `n` newlines (nothing on an empty page).
    fn pad(&mut self, n: usize) {
        if self.out.is_empty() {
            return;
        }
        let have = self.out.len() - self.out.trim_end_matches('\n').len();
        for _ in have..n {
            self.out.push('\n');
        }
    }

    fn close_code(&mut self) {
        if self.in_code {
            self.pad(bl::before_fence_close(self.last == Last::Header));
            self.out.push_str("```\n");
            self.in_code = false;
            self.last = Last::Fence;
        }
    }
}

impl Emitter<'_> {
    /// Emit the page into `out`; returns the emitted line indices in output order.
    pub fn emit(&self, items: &[Item], out: &mut String) -> Vec<u32> {
        let mut w = Writer {
            out,
            scratch: String::new(),
            raw: String::new(),
            tmp: String::new(),
            pieces: Vec::new(),
            in_code: false,
            last: Last::Nothing,
            level: 0,
            prev_block: None,
            prev_bottom: 0.0,
            body_seen: false,
            indent: 0,
            emitted: Vec::new(),
        };
        for (n, it) in items.iter().enumerate() {
            // A2.5: the page starts with content, also when the first boxes emitted nothing.
            // A6.8: a table follows the previous item after one blank line, not a separator.
            let table = matches!(it.kind, ItemKind::Table(_));
            if n > 0 && !w.out.is_empty() && !table {
                let jump = is_column_change(&items[n - 1].bbox, &it.bbox);
                w.pad(bl::between_regions(jump).0);
                w.out.push_str(bl::between_regions(jump).1);
            }
            w.prev_block = None;
            w.body_seen = false;
            match it.kind {
                ItemKind::Column(b) => {
                    self.column(&mut w, self.boxes[b as usize].clone(), it.bbox.x0)
                }
                ItemKind::Table(t) => self.table(&mut w, &self.tables[t as usize]),
            }
            w.close_code();
            w.pad(bl::REGION_END);
        }
        if !w.out.is_empty() {
            w.out.push_str(bl::PAGE_END);
        }
        w.emitted
    }

    fn table(&self, w: &mut Writer<'_>, t: &Table) {
        w.close_code();
        w.pad(bl::BEFORE_TABLE);
        match self.table_output {
            TableOutput::Markdown => tables::to_markdown(t, w.out),
            TableOutput::Html => {
                tables::to_html(t, w.out);
                w.out.push('\n');
            }
        }
        w.out.push_str(bl::AFTER_TABLE);
        w.last = Last::Table;
        w.prev_block = None;
        w.prev_bottom = t.grid.bbox.y1;
    }

    fn column(&self, w: &mut Writer<'_>, lines: core::ops::Range<u32>, x0: f32) {
        let mut li = lines.start;
        while li < lines.end {
            let line = &self.lines.lines[li as usize];
            let pieces = &self.lines.pieces[line.pieces.start as usize..line.pieces.end as usize];
            let kind = self.classify.classify(pieces);
            w.indent = self.classify.indent(line, pieces, x0);
            let last_li = li;
            w.scratch.clear();
            match kind {
                LineKind::Drop => {
                    li += 1;
                    continue;
                }
                LineKind::Header(_) => self.text(w, pieces, false),
                LineKind::Bullet { piece, start } => {
                    w.pieces.clear();
                    w.pieces.extend_from_slice(&pieces[piece as usize..]);
                    w.pieces[0].start = start;
                    let p = core::mem::take(&mut w.pieces);
                    self.text(w, &p, false);
                    w.pieces = p;
                }
                LineKind::Code | LineKind::InlineCode => self.text(w, pieces, true),
                LineKind::Body => self.text(w, pieces, false),
            }
            if !w.scratch.is_empty() {
                let bottom = self.lines.lines[last_li as usize].bbox.y1;
                self.write_line(w, kind, line.block, line.first);
                w.prev_bottom = bottom;
                w.prev_block = Some(line.block);
                w.emitted.extend(li..=last_li);
            }
            li = last_li + 1;
        }
    }

    /// Render and normalise pieces into the scratch line (joined header parts are normalised
    /// one by one, then joined with one space).
    fn text(&self, w: &mut Writer<'_>, pieces: &[Piece], plain: bool) {
        w.raw.clear();
        render_line(
            &self.inline,
            pieces,
            plain,
            w.indent,
            &mut w.raw,
            &mut w.tmp,
        );
        push_normalized(&mut w.scratch, &w.raw);
    }

    fn write_line(&self, w: &mut Writer<'_>, kind: LineKind, block: u32, bbox: crate::geom::Rect) {
        let new_block = w.prev_block != Some(block);
        let large_gap = bl::large_gap(w.prev_bottom, &bbox);
        match kind {
            LineKind::Header(level) => {
                // A1.7: a header line right after a header line of the same level (also across
                // blocks, as the corpus shows) continues it after one space.
                let continues = w.last == Last::Header && w.level == level && !w.in_code;
                if continues && w.out.ends_with('\n') && !w.out.ends_with("\n\n") {
                    w.out.pop();
                    w.out.push(' ');
                    w.out.push_str(&w.scratch);
                    w.out.push('\n');
                    return;
                }
                w.pad(if w.in_code { bl::in_code(new_block) } else { 1 });
                w.out.push_str(prefix(level));
                w.last = Last::Header;
                w.level = level;
            }
            LineKind::Code => {
                if w.in_code {
                    w.pad(bl::in_code(new_block));
                } else {
                    w.pad(bl::body(
                        w.last == Last::Header,
                        new_block,
                        large_gap && w.body_seen,
                    ));
                    w.out.push_str("```\n");
                    w.in_code = true;
                }
                w.last = Last::Code;
            }
            _ => {
                w.close_code();
                let after = matches!(w.last, Last::Header | Last::Fence);
                let mut n = bl::body(after, new_block, large_gap && w.body_seen);
                if bl::opens_bracket_paragraph(w.scratch.chars().next()) {
                    n = n.max(2);
                }
                w.pad(if matches!(kind, LineKind::Bullet { .. }) {
                    n.max(bl::BEFORE_BULLET)
                } else {
                    n
                });
                w.last = Last::Body;
                w.body_seen = true;
            }
        }
        match kind {
            LineKind::Bullet { .. } => {
                w.out
                    .extend(core::iter::repeat_n(' ', w.indent.div_ceil(2)));
                w.out.push_str("- ");
            }
            LineKind::InlineCode => w.out.push('`'),
            _ => {}
        }
        w.out.push_str(&w.scratch);
        if kind == LineKind::InlineCode {
            w.out.push('`');
        }
        w.out.push('\n');
    }
}
