//! Structured text: the page model, grouping, and the `get_text` outputs.

mod build;
pub mod json;
pub mod model;
mod spans;
mod superscript;
mod text;
mod tune;
mod words;

pub use model::{Block, BlockKind, Char, ImageInfo, Line, Span, TextPage};
pub use text::{blocks, text, BlockTuple};
pub use words::{words, WordTuple};

use crate::interp::RawPage;
use crate::options::{flags as F, ExtractOptions};

fn ligature(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{FB00}' => "ff",
        '\u{FB01}' => "fi",
        '\u{FB02}' => "fl",
        '\u{FB03}' => "ffi",
        '\u{FB04}' => "ffl",
        '\u{FB05}' => "\u{17F}t",
        '\u{FB06}' => "st",
        _ => return None,
    })
}

/// Groups a page's characters into the structured-text model.
pub fn build(raw: &RawPage, opts: ExtractOptions, width: f32, height: f32) -> TextPage {
    let mut b = build::Builder::new(raw, opts, width, height);
    let mut images = raw.images.iter().peekable();
    let keep_lig = opts.has(F::TEXT_PRESERVE_LIGATURES);
    let keep_ws = opts.has(F::TEXT_PRESERVE_WHITESPACE);
    for (i, rc) in raw.chars.iter().enumerate() {
        while let Some((_, info)) = images.next_if(|(at, _)| *at as usize <= i) {
            b.image(info.clone());
        }
        let mut rc = *rc;
        if !keep_ws && matches!(rc.c, '\t' | '\u{a0}') {
            rc.c = ' ';
        }
        match ligature(rc.c).filter(|_| !keep_lig) {
            Some(parts) => {
                let n = parts.chars().count() as f32;
                let step = rc.adv / n;
                for (k, c) in parts.chars().enumerate() {
                    let mut part = rc;
                    part.c = c;
                    part.adv = step;
                    part.origin.x = rc.origin.x + rc.dir.x * step * k as f32;
                    part.origin.y = rc.origin.y + rc.dir.y * step * k as f32;
                    part.bbox.x0 = rc.bbox.x0 + (rc.bbox.x1 - rc.bbox.x0) * k as f32 / n;
                    part.bbox.x1 = rc.bbox.x0 + (rc.bbox.x1 - rc.bbox.x0) * (k + 1) as f32 / n;
                    b.push(part);
                }
            }
            None => b.push(rc),
        }
    }
    for (_, info) in images {
        b.image(info.clone());
    }
    b.close_block();
    b.page
}
