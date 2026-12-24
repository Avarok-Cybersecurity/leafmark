//! Grouping thresholds, measured against the reference (spec 03 §7). Units: em of the size.

/// Gap from the previous glyph's advance end that inserts a synthetic space.
pub const SPACE_GAP: f32 = 0.15;
/// Gap on the same baseline that starts a new line in the same block.
pub const LINE_GAP: f32 = 0.8;
/// Backward movement on the same baseline tolerated within a line.
pub const BACKWARD_TOL: f32 = 0.5;
/// Perpendicular offset still on the same line (rise, sub/superscripts).
pub const BASELINE_TOL: f32 = 0.5;
/// Baseline-to-baseline distance that still continues a block.
pub const BLOCK_GAP: f32 = 1.5;
/// Minimum cosine between directions treated as equal.
pub const DIR_SAME: f32 = 0.999;
/// Size difference that splits spans.
pub const SIZE_EPS: f32 = 0.001;
