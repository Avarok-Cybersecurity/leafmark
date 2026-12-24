//! Inline markup of one line (A3, A8): runs of equal markup get their markers around the run
//! text, bold outermost and the link innermost; differing adjacent runs with no whitespace at
//! the boundary get one space between them (A3.9).

use alloc::string::String;

use super::chars::push_output_char;
use super::lines::{Piece, BREAK, JOIN, SPACE};
use super::style::{markup, SpanStyle, NO_LINK};
use crate::stext::model::TextPage;
use crate::vector::Link;

/// What the renderer reads.
#[derive(Debug, Clone, Copy)]
pub struct InlineCtx<'a> {
    /// The page.
    pub page: &'a TextPage,
    /// Per-span styles.
    pub styles: &'a [SpanStyle],
    /// The page's links.
    pub links: &'a [Link],
    /// `use_glyphs`.
    pub use_glyphs: bool,
}

/// Opening markers, outermost first (`<sup>_∗_</sup>` on the corpus: superscript outside italic); the closing ones are the same list reversed.
const MARKERS: [(u8, &str, &str); 6] = [
    (markup::SUP, "<sup>", "</sup>"),
    (markup::BOLD, "**", "**"),
    (markup::ITALIC, "_", "_"),
    (markup::STRIKE, "~~", "~~"),
    (markup::UNDERLINE, "<u>", "</u>"),
    (markup::MONO, "`", "`"),
];

fn key(ctx: &InlineCtx<'_>, p: &Piece) -> (u8, u32) {
    let s = ctx.styles[p.span as usize];
    (s.markup, s.link)
}

fn push_text(ctx: &InlineCtx<'_>, p: &Piece, out: &mut String) {
    let unmapped = ctx.styles[p.span as usize].unmapped;
    for ch in &ctx.page.chars[p.start as usize..p.end as usize] {
        push_output_char(out, ch.c, unmapped, ctx.use_glyphs);
    }
}

fn open(m: u8, link: u32, out: &mut String) {
    for &(bit, o, _) in &MARKERS {
        if m & bit != 0 {
            out.push_str(o);
        }
    }
    if link != NO_LINK {
        out.push('[');
    }
}

fn close(ctx: &InlineCtx<'_>, m: u8, link: u32, out: &mut String) {
    if link != NO_LINK {
        out.push_str("](");
        out.push_str(ctx.links[link as usize].uri.as_deref().unwrap_or(""));
        out.push(')');
    }
    for &(bit, _, c) in MARKERS.iter().rev() {
        if m & bit != 0 {
            out.push_str(c);
        }
    }
}

/// Append the line to `out`. `plain` drops all markup (code blocks, A5.1).
/// `tmp` is a reusable buffer. Each run (the pieces between two markers) carries the markup of
/// its first piece; a [`SPACE`] marker becomes one space unless whitespace is already there, a
/// [`BREAK`] marker the same but only when the markup changes (A3.9), a [`JOIN`] nothing.
pub fn render_line(
    ctx: &InlineCtx<'_>,
    pieces: &[Piece],
    plain: bool,
    out: &mut String,
    tmp: &mut String,
) {
    let mut i = 0;
    let mut gap = false;
    let mut brk = false;
    let mut prev_key: Option<(u8, u32)> = None;
    let mut prev_ends_ws = true;
    while i < pieces.len() {
        if pieces[i].span >= JOIN {
            gap |= pieces[i].span == SPACE;
            brk |= pieces[i].span == BREAK;
            i += 1;
            continue;
        }
        let k = if plain {
            (0, NO_LINK)
        } else {
            key(ctx, &pieces[i])
        };
        // A run continues over touching spans with the same markup (`_fT_` from two fonts).
        let mut j = i + 1;
        loop {
            while j < pieces.len() && pieces[j].span < JOIN {
                j += 1;
            }
            let continues = j + 1 < pieces.len()
                && pieces[j].span == BREAK
                && pieces[j + 1].span < JOIN
                && (plain || key(ctx, &pieces[j + 1]) == k);
            if !continues {
                break;
            }
            j += 2;
        }
        let run = &pieces[i..j];
        i = j;
        tmp.clear();
        for p in run.iter().filter(|p| p.span < JOIN) {
            push_text(ctx, p, tmp);
        }
        if tmp.is_empty() {
            continue;
        }
        let styled = k != (0, NO_LINK);
        // A3.10: markers wrap the text; whitespace at the run's ends stays outside them.
        let core = tmp.trim_matches(' ');
        let lead = tmp.len() - tmp.trim_start_matches(' ').len();
        let trail = tmp.len() - tmp.trim_end_matches(' ').len();
        if core.is_empty() {
            out.push_str(tmp);
            prev_ends_ws = true;
            (gap, brk) = (false, false);
            continue;
        }
        let wanted = gap || (brk && prev_key.is_some_and(|pk| pk != k));
        if wanted && !prev_ends_ws && lead == 0 && !(no_space_before(core) && !styled) {
            out.push(' ');
        }
        (gap, brk) = (false, false);
        prev_key = Some(k);
        out.push_str(&tmp[..lead]);
        if styled {
            open(k.0, k.1, out);
        }
        out.push_str(core);
        if styled {
            close(ctx, k.0, k.1, out);
        }
        out.push_str(&tmp[tmp.len() - trail..]);
        prev_ends_ws = trail > 0;
    }
}

/// A3.9 exception seen on the corpus (`_ht_, as`, `**z**, the`): no space is inserted before an
/// unstyled run starting with a comma; `.`, `)`, digits and styled runs (`1 _, ..., xn_`) still
/// get one. Open choice, see the design note.
fn no_space_before(text: &str) -> bool {
    text.starts_with(',')
}
