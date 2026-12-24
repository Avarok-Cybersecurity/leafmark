//! What an output line is: header (A1.5, first span decides), code (A5.1, every visible span
//! monospaced), list bullet (A4.1/A4.2), a lone bullet glyph (A4.5, dropped) or body text.

use super::chars::{is_bullet, is_py_space};
use super::headers::{HeaderSource, SpanRef};
use super::lines::{OutLine, Piece, JOIN, SPACE};
use super::style::{markup, SpanStyle};
use crate::stext::model::TextPage;

/// The role of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// `#`×level header.
    Header(u8),
    /// Monospaced line in a fenced block.
    Code,
    /// Monospaced line with `ignore_code`: wrapped in backticks.
    InlineCode,
    /// `- ` item; the text starts at char `start` of piece `piece` (indices within the line).
    Bullet {
        /// Piece holding the first character after the bullet.
        piece: u32,
        /// Character index (into `TextPage::chars`) where the item text starts.
        start: u32,
    },
    /// Nothing to output.
    Drop,
    /// Ordinary text.
    Body,
}

/// Classification inputs.
#[derive(Clone, Copy)]
pub struct Classifier<'a> {
    /// The page.
    pub page: &'a TextPage,
    /// 0-based page number.
    pub page_number: u32,
    /// Per-span styles.
    pub styles: &'a [SpanStyle],
    /// Header levels.
    pub headers: &'a (dyn HeaderSource + Sync),
    /// `ignore_code`.
    pub ignore_code: bool,
}

impl Classifier<'_> {
    /// Classify a line.
    pub fn classify(&self, pieces: &[Piece]) -> LineKind {
        // Measured: the line's largest run decides its level, a run (touching spans of one
        // font and flags) counting with its first span's size: `small `(11) + `BIG`(20) is a
        // header, `BY`(14) + ` J`(20) + `OINTLY`(14) in one font is a level-14 line.
        let size = |p: &Piece| self.page.spans[p.span as usize].size;
        let Some(first) = pieces
            .iter()
            .enumerate()
            .filter(|(i, p)| p.span < JOIN && (*i == 0 || pieces[i - 1].span >= JOIN))
            .map(|(_, p)| p)
            .reduce(|a, b| if size(b) > size(a) { b } else { a })
        else {
            return LineKind::Drop;
        };
        let span = SpanRef {
            page: self.page,
            page_number: self.page_number,
            index: first.span,
        };
        let level = self.headers.header_level(span);
        if level > 0 {
            return LineKind::Header(level.min(6));
        }
        if self.all_mono(pieces) {
            return if self.ignore_code {
                LineKind::InlineCode
            } else {
                LineKind::Code
            };
        }
        self.bullet(pieces).unwrap_or(LineKind::Body)
    }

    fn all_mono(&self, pieces: &[Piece]) -> bool {
        pieces
            .iter()
            .filter(|p| p.span < JOIN && !self.blank(p))
            .all(|p| self.styles[p.span as usize].markup & markup::MONO != 0)
    }

    fn blank(&self, p: &Piece) -> bool {
        self.page.chars[p.start as usize..p.end as usize]
            .iter()
            .all(|c| c.c.is_whitespace())
    }

    /// Measured: a list marker is preceded by `round(dx / w)` spaces (half to even) in the raw
    /// line, `dx` the line's offset from its column box and `w` its mean character width (box
    /// width over the characters of its spans); A2.7's pair pass then halves them.
    pub fn indent(&self, line: &OutLine, pieces: &[Piece], box_x0: f32) -> usize {
        let chars: u32 = pieces
            .iter()
            .take_while(|p| p.span != JOIN)
            .filter(|p| p.span < JOIN)
            .map(|p| p.end - p.start)
            .sum();
        let (dx, width) = (line.first.x0 - box_x0, line.first.width());
        if chars == 0 || width <= 0.0 || dx <= 0.0 {
            return 0;
        }
        libm::rintf(dx / (width / chars as f32)) as usize
    }

    /// A4.1/A4.2/A4.5: the first visible character is a bullet followed by whitespace, or the
    /// line is that bullet alone. A joining space counts as whitespace.
    fn bullet(&self, pieces: &[Piece]) -> Option<LineKind> {
        let page = self.page;
        let mut it = pieces.iter().enumerate().flat_map(|(pi, p)| {
            let n = match p.span {
                SPACE => 1,
                s if s >= JOIN => 0,
                _ => p.end - p.start,
            };
            (0..n).map(move |k| {
                let c = if p.span == SPACE {
                    ' '
                } else {
                    page.chars[(p.start + k) as usize].c
                };
                (pi, p.start + k, c)
            })
        });
        let (_, _, b) = it.by_ref().find(|&(_, _, c)| !is_py_space(c))?;
        if !is_bullet(b) {
            return None;
        }
        match it.next() {
            None => Some(LineKind::Drop),
            Some((_, _, c)) if !is_py_space(c) => None,
            Some((pi, ci, _)) => match it.find(|&(_, _, c)| !is_py_space(c)) {
                None => Some(LineKind::Drop),
                Some(_) if pieces[pi].span == SPACE => {
                    let next = pi + 1;
                    Some(LineKind::Bullet {
                        piece: next as u32,
                        start: pieces[next].start,
                    })
                }
                Some(_) => Some(LineKind::Bullet {
                    piece: pi as u32,
                    start: ci + 1,
                }),
            },
        }
    }
}
