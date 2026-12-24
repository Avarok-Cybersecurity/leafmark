//! Grouping thresholds, measured black-box against the reference (spec 03 §7 and probes of
//! single glyph pairs). Units: em of the new character's size unless noted.

/// Gap from the previous glyph's advance end that inserts a synthetic space.
pub const SPACE_GAP: f32 = 0.15;
/// Gap above which the synthetic space is "large" (own span, char flag 512).
pub const LARGE_SPACE_GAP: f32 = 0.30;
/// Gap (forwards or backwards) on the same baseline that starts a new line in the block.
pub const LINE_GAP: f32 = 0.8;
/// Baseline offset, in em of the smaller size, below which glyphs share a line.
pub const BASELINE_TOL: f32 = 0.8;
/// Baseline distance, in em of the smaller size, that still continues a block.
pub const BLOCK_GAP: f32 = 1.5;
/// How far (points) a new line may start right of the previous line and stay in the block.
pub const BLOCK_INDENT_TOL: f32 = 0.5;
/// Distance (em) under which a repeat of the previous character is overprint and dropped.
pub const DUPLICATE_DIST: f32 = 0.1;
/// Minimum cosine between directions treated as equal.
pub const DIR_SAME: f32 = 0.999;
/// Size difference that splits spans.
pub const SIZE_EPS: f32 = 0.001;
/// `char_flags` bit of a large synthetic space.
pub const LARGE_SPACE_FLAG: u32 = 512;
