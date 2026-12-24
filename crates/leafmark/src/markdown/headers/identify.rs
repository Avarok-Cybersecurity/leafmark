//! `IdentifyHeaders` (spec 02 A1.1–A1.4) as a parallel-friendly reduction: each page yields a
//! [`SizeHistogram`], histograms merge by addition (associative, commutative), and the merged
//! histogram builds the size → level table once.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::{HeaderSource, SpanRef};
use crate::stext::model::TextPage;

/// Character count per rounded font size.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SizeHistogram {
    counts: BTreeMap<i32, u64>,
}

/// Python's `round` on a size: half to even (`12.5 → 12`, `13.5 → 14`).
pub fn round_size(size: f32) -> i32 {
    libm::rintf(size) as i32
}

impl SizeHistogram {
    /// One page's histogram: each span's rounded size weighted by its character count;
    /// whitespace-only spans are ignored (A1.1). Spans smaller than `min_size` do not count
    /// (the `fontsize_limit` reading recorded in `docs/design/11-markdown.md`).
    pub fn from_page(page: &TextPage, min_size: f32) -> Self {
        let mut h = Self::default();
        for s in &page.spans {
            if s.size < min_size {
                continue;
            }
            let chars = &page.chars[s.chars.start as usize..s.chars.end as usize];
            if chars.iter().all(|c| c.c.is_whitespace()) {
                continue;
            }
            h.add(round_size(s.size), chars.len() as u64);
        }
        h
    }

    /// Count `n` characters at a rounded size.
    pub fn add(&mut self, size: i32, n: u64) {
        *self.counts.entry(size).or_insert(0) += n;
    }

    /// Merge another histogram into this one.
    pub fn merge(mut self, other: &SizeHistogram) -> Self {
        for (&k, &v) in &other.counts {
            self.add(k, v);
        }
        self
    }

    /// The most frequent size; ties go to the smaller size (open choice, see the design note).
    pub fn body_size(&self) -> Option<i32> {
        let mut best: Option<(i32, u64)> = None;
        for (&k, &v) in &self.counts {
            if best.is_none_or(|(_, bv)| v > bv) {
                best = Some((k, v));
            }
        }
        best.map(|(k, _)| k)
    }
}

/// The size → level table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifyHeaders {
    /// `(rounded size, level)`, largest size first.
    levels: Vec<(i32, u8)>,
    /// Smallest header size − 1, or the effective body limit when there are no headers.
    pub body_limit: i32,
}

impl IdentifyHeaders {
    /// Build from a document histogram (A1.2, A1.3).
    pub fn from_histogram(h: &SizeHistogram, body_limit: f32, max_levels: u8) -> Self {
        let limit = round_body_limit(body_limit).max(h.body_size().unwrap_or(i32::MIN));
        let levels: Vec<(i32, u8)> = h
            .counts
            .keys()
            .rev()
            .filter(|&&s| s > limit)
            .take(usize::from(max_levels))
            .enumerate()
            .map(|(i, &s)| (s, i as u8 + 1))
            .collect();
        let body_limit = levels.last().map_or(limit, |&(s, _)| s - 1);
        Self { levels, body_limit }
    }

    /// The `header_id` map as `(size, level)` pairs, largest size first.
    pub fn header_id(&self) -> &[(i32, u8)] {
        &self.levels
    }

    /// Level for a font size (0 = body).
    pub fn level_for_size(&self, size: f32) -> u8 {
        let r = round_size(size);
        self.levels
            .iter()
            .find(|&&(s, _)| s == r)
            .map_or(0, |&(_, l)| l)
    }
}

/// `body_limit` is compared against integer sizes; a fractional limit keeps sizes ≤ it as body.
fn round_body_limit(limit: f32) -> i32 {
    libm::floorf(limit) as i32
}

impl HeaderSource for IdentifyHeaders {
    fn header_level(&self, span: SpanRef<'_>) -> u8 {
        self.level_for_size(span.size())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hist(pairs: &[(i32, u64)]) -> SizeHistogram {
        let mut h = SizeHistogram::default();
        for &(s, n) in pairs {
            h.add(s, n);
        }
        h
    }

    #[test]
    fn rounding_is_half_to_even() {
        assert_eq!(round_size(12.5), 12);
        assert_eq!(round_size(13.5), 14);
        assert_eq!(round_size(12.49), 12);
        assert_eq!(round_size(12.51), 13);
    }

    #[test]
    fn headings_pdf_table() {
        // A1.4: body 11, limit 12 → {24:#, 18:##, 14:###, 13:####}, body_limit 12.
        let h = hist(&[
            (24, 13),
            (11, 600),
            (18, 17),
            (14, 12),
            (13, 14),
            (8, 16),
            (2, 16),
        ]);
        let t = IdentifyHeaders::from_histogram(&h, 12.0, 6);
        assert_eq!(t.header_id(), &[(24, 1), (18, 2), (14, 3), (13, 4)]);
        assert_eq!(t.body_limit, 12);
    }

    #[test]
    fn char_weighting_decides_the_body_size() {
        // A1.1 hfreq: 20 chars at 14 pt vs 231 chars at 10 pt → body 10, 14 is a header.
        let t = IdentifyHeaders::from_histogram(&hist(&[(14, 20), (10, 231)]), 12.0, 6);
        assert_eq!(t.header_id(), &[(14, 1)]);
    }

    #[test]
    fn body_size_above_the_limit_raises_it() {
        let t = IdentifyHeaders::from_histogram(&hist(&[(16, 900), (20, 30), (17, 40)]), 12.0, 6);
        assert_eq!(t.header_id(), &[(20, 1), (17, 2)]);
        assert_eq!(t.body_limit, 16);
    }

    #[test]
    fn sizes_beyond_max_levels_are_body() {
        let sizes = [30, 28, 26, 24, 22, 20, 18, 16, 14];
        let mut h = hist(&[(11, 10_000)]);
        for s in sizes {
            h.add(s, 5);
        }
        let t = IdentifyHeaders::from_histogram(&h, 12.0, 6);
        assert_eq!(t.level_for_size(20.0), 6);
        assert_eq!(t.level_for_size(18.0), 0);
        let t2 = IdentifyHeaders::from_histogram(&h, 12.0, 2);
        assert_eq!(t2.header_id(), &[(30, 1), (28, 2)]);
    }

    #[test]
    fn merge_is_order_independent() {
        let a = hist(&[(11, 5), (14, 2)]);
        let b = hist(&[(11, 1), (20, 9)]);
        assert_eq!(a.clone().merge(&b), b.merge(&a));
    }
}
