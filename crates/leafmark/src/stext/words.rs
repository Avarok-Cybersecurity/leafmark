//! `get_text("words")` (spec 03 §6.4) and the `sort=True` text layout (§6.2).

use alloc::string::String;
use alloc::vec::Vec;

use super::model::{BlockKind, TextPage};
use super::text::line_text;
use crate::geom::Rect;

/// One `words` tuple.
#[derive(Debug, Clone, PartialEq)]
pub struct WordTuple {
    /// Union of the word's character boxes.
    pub bbox: Rect,
    /// The word.
    pub text: String,
    /// Block number.
    pub block: u32,
    /// Line number within the block.
    pub line: u32,
    /// Word number within the line.
    pub word: u32,
}

/// Characters that end a word (measured: controls, space and NBSP; not the other Unicode spaces).
fn is_word_break(c: char) -> bool {
    c <= ' ' || c == '\u{a0}'
}

/// Splits lines into words at whitespace and at any char of `delimiters`.
pub fn words(page: &TextPage, delimiters: &str, sort: bool) -> Vec<WordTuple> {
    let mut out = Vec::new();
    for b in &page.blocks {
        let BlockKind::Text(r) = &b.kind else {
            continue;
        };
        for (li, l) in page.lines[r.start as usize..r.end as usize]
            .iter()
            .enumerate()
        {
            let mut word = String::new();
            let mut bbox: Option<Rect> = None;
            let mut wn = 0u32;
            let mut flush =
                |word: &mut String, bbox: &mut Option<Rect>, out: &mut Vec<WordTuple>| {
                    if let Some(bb) = bbox.take().filter(|b| !b.is_empty()) {
                        out.push(WordTuple {
                            bbox: bb,
                            text: core::mem::take(word),
                            block: b.number,
                            line: li as u32,
                            word: wn,
                        });
                        wn += 1;
                    }
                    word.clear();
                };
            for s in &page.spans[l.spans.start as usize..l.spans.end as usize] {
                for c in &page.chars[s.chars.start as usize..s.chars.end as usize] {
                    if is_word_break(c.c) || delimiters.contains(c.c) {
                        flush(&mut word, &mut bbox, &mut out);
                        continue;
                    }
                    word.push(c.c);
                    bbox = Some(bbox.map_or(c.bbox, |x| x.include(&c.bbox)));
                }
            }
            flush(&mut word, &mut bbox, &mut out);
        }
    }
    if sort {
        out.sort_by(|a, b| {
            a.bbox
                .y1
                .total_cmp(&b.bbox.y1)
                .then(a.bbox.x0.total_cmp(&b.bbox.x0))
        });
    }
    out
}

/// `text` with `sort=True`: rows top to bottom, same-baseline lines padded onto one row.
pub(super) fn sorted_text(page: &TextPage) -> String {
    let mut lines: Vec<(Rect, String)> = Vec::new();
    for b in &page.blocks {
        let BlockKind::Text(r) = &b.kind else {
            continue;
        };
        for l in &page.lines[r.start as usize..r.end as usize] {
            let mut s = String::new();
            line_text(page, l, &mut s);
            lines.push((l.bbox, s));
        }
    }
    lines.sort_by(|a, b| a.0.y1.total_cmp(&b.0.y1).then(a.0.x0.total_cmp(&b.0.x0)));
    let unit = 4.0f32;
    let mut out = String::new();
    let mut i = 0;
    let mut last_y1: Option<(f32, f32)> = None;
    while i < lines.len() {
        let y1 = lines[i].0.y1;
        let h = lines[i].0.height().max(1.0);
        let mut j = i + 1;
        while j < lines.len() && (lines[j].0.y1 - y1).abs() <= h * 0.3 {
            j += 1;
        }
        if let Some((py, ph)) = last_y1 {
            if lines[i].0.y0 - py > ph * 0.8 {
                out.push('\n');
            }
        }
        let mut row: Vec<&(Rect, String)> = lines[i..j].iter().collect();
        row.sort_by(|a, b| a.0.x0.total_cmp(&b.0.x0));
        let mut col = 0usize;
        for (k, (r, s)) in row.iter().enumerate() {
            let target = (r.x0 / unit) as usize;
            if k > 0 {
                let pad = target.saturating_sub(col).max(1);
                out.extend(core::iter::repeat_n(' ', pad));
                col += pad;
            }
            out.push_str(s);
            col += s.chars().count();
        }
        out.push('\n');
        last_y1 = Some((row.iter().map(|r| r.0.y1).fold(f32::MIN, f32::max), h));
        i = j;
    }
    out
}
