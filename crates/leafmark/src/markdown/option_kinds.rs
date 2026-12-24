//! Value types of individual `to_markdown` options (spec 01 §3). Defaults live in
//! [`super::options::Options::default`] only.

use alloc::vec::Vec;

use super::error::Error;

/// Border areas to ignore (`margins`), in points of the displayed page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    /// Left border.
    pub left: f32,
    /// Top border.
    pub top: f32,
    /// Right border.
    pub right: f32,
    /// Bottom border.
    pub bottom: f32,
}

impl Margins {
    /// The one-number form: all four sides.
    pub const fn uniform(m: f32) -> Self {
        Self {
            left: m,
            top: m,
            right: m,
            bottom: m,
        }
    }

    /// The two-number form `(top, bottom)`.
    pub const fn top_bottom(top: f32, bottom: f32) -> Self {
        Self {
            left: 0.0,
            top,
            right: 0.0,
            bottom,
        }
    }

    /// The four-number form `(left, top, right, bottom)`.
    pub const fn ltrb(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// From the Python value: a sequence of 1, 2 or 4 numbers.
    pub fn from_values(v: &[f32]) -> Result<Self, Error> {
        match *v {
            [m] => Ok(Self::uniform(m)),
            [t, b] => Ok(Self::top_bottom(t, b)),
            [l, t, r, b] => Ok(Self::ltrb(l, t, r, b)),
            _ => Err(Error::InvalidOption("margins must have 1, 2 or 4 values")),
        }
    }
}

/// `table_strategy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableStrategy {
    /// `'lines_strict'`: ruling lines; fill-only backgrounds ignored.
    LinesStrict,
    /// `'lines'`: every vector graphic contributes edges.
    Lines,
    /// `None`: no table detection.
    Disabled,
}

/// `table_output`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableOutput {
    /// GitHub pipe table.
    Markdown,
    /// Single-line HTML table.
    Html,
}

/// Page selection (`pages`): 0-based, negatives count from the end; order and duplicates kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageSelection {
    /// `None`: every page in order.
    All,
    /// The given indices, as given.
    List(Vec<i64>),
}
