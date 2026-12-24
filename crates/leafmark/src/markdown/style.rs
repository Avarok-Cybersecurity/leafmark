//! Span markup (A3): style bits from font flags, char flags, fake bold and decoration rules
//! found in the vector graphics; link targets (A8).

use alloc::vec::Vec;

use crate::stext::model::{char_flags, font_flags, TextPage};
use crate::vector::{Drawing, Link, Segment};

/// Markup bits of a span.
pub mod markup {
    /// `**…**`
    pub const BOLD: u8 = 1;
    /// `_…_`
    pub const ITALIC: u8 = 2;
    /// `` `…` ``
    pub const MONO: u8 = 4;
    /// `<sup>…</sup>`
    pub const SUP: u8 = 8;
    /// `~~…~~`
    pub const STRIKE: u8 = 16;
    /// `<u>…</u>`
    pub const UNDERLINE: u8 = 32;
}

/// "No link" in [`SpanStyle::link`].
pub const NO_LINK: u32 = u32::MAX;

/// Output-relevant facts about one span.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanStyle {
    /// [`markup`] bits.
    pub markup: u8,
    /// Index into the page's links of the URI link wrapping the span, or [`NO_LINK`].
    pub link: u32,
    /// The characters are CID/GID fallbacks, not Unicode.
    pub unmapped: bool,
}

/// A horizontal rule that can underline or strike text: `y` and its x extent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HRule {
    /// Vertical position.
    pub y: f32,
    /// Left end.
    pub x0: f32,
    /// Right end.
    pub x1: f32,
}

/// Thickest filled rectangle still read as a decoration line.
const DECORATION_MAX_THICKNESS: f32 = 2.0;

/// Horizontal rules of the page, sorted by y.
pub fn decoration_rules<'a>(drawings: impl IntoIterator<Item = &'a Drawing>) -> Vec<HRule> {
    let mut v = Vec::new();
    for d in drawings {
        for seg in &d.items {
            match *seg {
                Segment::Line(p, q) if d.stroke.is_some() && p.y == q.y => {
                    v.push(HRule {
                        y: p.y,
                        x0: p.x.min(q.x),
                        x1: p.x.max(q.x),
                    });
                }
                Segment::Rect(r)
                    if r.height() <= DECORATION_MAX_THICKNESS && r.width() > r.height() =>
                {
                    v.push(HRule {
                        y: (r.y0 + r.y1) / 2.0,
                        x0: r.x0,
                        x1: r.x1,
                    });
                }
                _ => {}
            }
        }
    }
    v.sort_by(|a, b| a.y.total_cmp(&b.y));
    v
}

/// Measured against MuPDF's collected styles (a 0.4 pt rule swept across Helvetica, Times and
/// Courier at 10 and 20 pt): with `d` the rule's offset below the baseline, a rule covering at
/// least half the span underlines it for `0 <= d < 2·|descender|`, strikes it for
/// `-0.8·ascender <= d < 0`, and underlines it again in the top band
/// `-ascender <= d < -0.8·ascender` (ascender and descender in points).
pub fn decoration(rules: &[HRule], baseline: f32, asc: f32, desc: f32, x0: f32, x1: f32) -> u8 {
    let lo = baseline - asc;
    let hi = baseline + 2.0 * desc.abs();
    let start = rules.partition_point(|r| r.y < lo);
    let mut bits = 0;
    for r in rules[start..].iter().take_while(|r| r.y < hi) {
        let overlap = r.x1.min(x1) - r.x0.max(x0);
        if overlap < 0.5 * (x1 - x0) {
            continue;
        }
        let d = r.y - baseline;
        if d >= 0.0 || d < -0.8 * asc {
            bits |= markup::UNDERLINE;
        } else {
            bits |= markup::STRIKE;
        }
    }
    bits
}

/// The style of every span. `fake_bold` comes from de-duplication; `rules` is empty when
/// vector graphics are disabled.
pub fn span_styles(
    page: &TextPage,
    fake_bold: &[bool],
    rules: &[HRule],
    links: &[Link],
) -> Vec<SpanStyle> {
    page.spans
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut m = 0;
            if s.flags & font_flags::BOLD != 0
                || s.char_flags & char_flags::BOLD != 0
                || fake_bold[i]
            {
                m |= markup::BOLD;
            }
            if s.flags & font_flags::ITALIC != 0 {
                m |= markup::ITALIC;
            }
            if s.flags & font_flags::MONOSPACED != 0 {
                m |= markup::MONO;
            }
            if s.flags & font_flags::SUPERSCRIPT != 0 {
                m |= markup::SUP;
            }
            if s.char_flags & char_flags::STRIKEOUT != 0 {
                m |= markup::STRIKE;
            }
            if s.char_flags & char_flags::UNDERLINE != 0 {
                m |= markup::UNDERLINE;
            }
            m |= decoration(
                rules,
                s.origin.y,
                s.ascender * s.size,
                s.descender * s.size,
                s.bbox.x0,
                s.bbox.x1,
            );
            let link = links
                .iter()
                .position(|l| l.uri.is_some() && !l.from.intersect(&s.bbox).is_empty())
                .map_or(NO_LINK, |p| p as u32);
            let unmapped =
                s.char_flags & (char_flags::UNICODE_IS_CID | char_flags::UNICODE_IS_GID) != 0;
            SpanStyle {
                markup: m,
                link,
                unmapped,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoration_bands_follow_the_font_metrics() {
        let rule = |y: f32| HRule {
            y,
            x0: 0.0,
            x1: 50.0,
        };
        // Helvetica 20 pt: ascender 21.5 pt, descender -5.98 pt, baseline 100.
        let at = |y: f32| decoration(&[rule(y)], 100.0, 21.5, -5.98, 0.0, 40.0);
        assert_eq!(at(100.0), markup::UNDERLINE);
        assert_eq!(at(111.8), markup::UNDERLINE);
        assert_eq!(at(112.2), 0);
        assert_eq!(at(99.9), markup::STRIKE);
        assert_eq!(at(83.0), markup::STRIKE);
        assert_eq!(at(82.6), markup::UNDERLINE);
        assert_eq!(at(78.6), markup::UNDERLINE);
        assert_eq!(at(78.4), 0);
        // A rule covering less than half the span does not decorate it.
        assert_eq!(
            decoration(&[rule(101.0)], 100.0, 21.5, -5.98, 0.0, 200.0),
            0
        );
    }
}
