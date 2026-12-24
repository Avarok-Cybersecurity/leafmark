//! Inline markup of one line (A3, A8): runs of equal markup get their markers around the run
//! text, bold outermost and the link innermost; differing adjacent runs with no whitespace at
//! the boundary get one space between them (A3.9).

use alloc::string::String;

use super::chars::{is_bullet, push_output_char};
use super::lines::{Piece, JOIN, SPACE};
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
/// its first piece; a [`SPACE`] marker becomes one space unless whitespace is already there
/// (A3.9, measured: also between runs of equal markup), a [`JOIN`] marker nothing.
pub fn render_line(
    ctx: &InlineCtx<'_>,
    pieces: &[Piece],
    plain: bool,
    indent: usize,
    out: &mut String,
    tmp: &mut String,
) {
    let mut i = 0;
    let mut gap = false;
    let mut prev_ends_ws = true;
    while i < pieces.len() {
        if pieces[i].span >= JOIN {
            gap |= pieces[i].span == SPACE;
            i += 1;
            continue;
        }
        let k = if plain {
            (0, NO_LINK)
        } else {
            key(ctx, &pieces[i])
        };
        let mut j = i + 1;
        while j < pieces.len() && pieces[j].span < JOIN {
            j += 1;
        }
        let run = &pieces[i..j];
        i = j;
        tmp.clear();
        for p in run {
            push_text(ctx, p, tmp);
        }
        if tmp.is_empty() {
            continue;
        }
        let styled = k != (0, NO_LINK);
        // A3.10: markers wrap the text; whitespace at the run's ends stays outside them.
        let mut core = tmp.trim_matches(' ');
        let mid_bullet = !out.is_empty() && starts_with_bullet(core);
        if mid_bullet {
            core = core[core.chars().next().map_or(0, char::len_utf8)..].trim_start_matches(' ');
        }
        let lead = tmp.len() - tmp.trim_start_matches(' ').len();
        let trail = tmp.len() - tmp.trim_end_matches(' ').len();
        if core.is_empty() {
            out.push_str(tmp);
            prev_ends_ws = true;
            gap = false;
            continue;
        }
        if gap && !prev_ends_ws && lead == 0 && !(no_space_before(core) && !styled) {
            out.push(' ');
        }
        gap = false;
        out.push_str(&tmp[..lead]);
        if mid_bullet {
            out.extend(::core::iter::repeat_n(' ', indent));
            out.push_str("- ");
        }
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

/// Measured: a run later in a line that starts with a bullet and a space becomes a list marker
/// at the line's indent (gpt3's `**2D+** – The model` → `**2D+**     - The model`).
fn starts_with_bullet(core: &str) -> bool {
    let mut c = core.chars();
    c.next().is_some_and(is_bullet) && c.next() == Some(' ')
}

/// A3.9 exception seen on the corpus (`_ht_, as`, `**z**, the`): no space is inserted before an
/// unstyled run starting with a comma; `.`, `)`, digits and styled runs (`1 _, ..., xn_`) still
/// get one. Open choice, see the design note.
fn no_space_before(text: &str) -> bool {
    text.starts_with(',')
}
