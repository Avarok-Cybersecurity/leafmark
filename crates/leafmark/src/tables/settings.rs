//! Table-finder parameters, in one place. The tolerances are the finder's documented
//! `find_tables` defaults (snap/join/intersection 3 pt, minimum edge length 3 pt).

/// Finder parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableSettings {
    /// `lines_strict`: fill-only rectangles count only when thin (rules), never as borders.
    pub strict: bool,
    /// A line whose ends differ by at most this much across its direction is axis-parallel.
    pub axis_tolerance: f32,
    /// A rectangle at most this thick is a rule.
    pub thin_rect: f32,
    /// Parallel rules this close share one coordinate.
    pub snap_tolerance: f32,
    /// Collinear rules this close become one.
    pub join_tolerance: f32,
    /// A horizontal and a vertical rule this close intersect.
    pub intersection_tolerance: f32,
    /// Shorter rules are dropped.
    pub min_edge_length: f32,
    /// Fewer cells than this is not a table (open choice, see `docs/design/11-markdown.md`).
    pub min_cells: usize,
    /// Measured: a grid of one row or one column is no table (its text stays body text).
    pub min_rows: usize,
    /// See `min_rows`.
    pub min_cols: usize,
}

impl TableSettings {
    /// The settings for `lines_strict` (`strict = true`) or `lines`.
    pub const fn new(strict: bool) -> Self {
        Self {
            strict,
            axis_tolerance: 1.0,
            thin_rect: 3.0,
            snap_tolerance: 3.0,
            join_tolerance: 3.0,
            intersection_tolerance: 3.0,
            min_edge_length: 3.0,
            min_cells: 2,
            min_rows: 2,
            min_cols: 2,
        }
    }
}
