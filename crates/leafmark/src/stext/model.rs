//! The structured-text page model: the contract between extraction (which fills it) and every
//! output (`get_text` modes, Markdown). Flat arrays with index ranges; nothing per glyph is
//! allocated. Field meanings follow `docs/spec/03-pymupdf-text-api.md` §6.5 and §7.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::ops::Range;

use crate::geom::{Point, Rect};

/// Font-flag bits of a span (`flags` in `get_text("dict")`).
pub mod font_flags {
    /// Smaller and raised relative to its line.
    pub const SUPERSCRIPT: u32 = 1;
    /// Italic or oblique.
    pub const ITALIC: u32 = 2;
    /// Serif face.
    pub const SERIF: u32 = 4;
    /// Monospaced face.
    pub const MONOSPACED: u32 = 8;
    /// Bold face.
    pub const BOLD: u32 = 16;
}

/// Character-flag bits of a span (`char_flags` in `get_text("dict")`).
pub mod char_flags {
    /// Struck out.
    pub const STRIKEOUT: u32 = 1;
    /// Underlined.
    pub const UNDERLINE: u32 = 2;
    /// Synthetic (inserted gap space).
    pub const SYNTHETIC: u32 = 4;
    /// Fake bold (overprinted duplicate).
    pub const BOLD: u32 = 8;
    /// Filled.
    pub const FILLED: u32 = 16;
    /// Stroked.
    pub const STROKED: u32 = 32;
    /// Clipped.
    pub const CLIPPED: u32 = 64;
    /// The Unicode value is a CID.
    pub const UNICODE_IS_CID: u32 = 128;
    /// The Unicode value is a GID.
    pub const UNICODE_IS_GID: u32 = 256;
}

/// One character as extracted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Char {
    /// The Unicode scalar.
    pub c: char,
    /// Baseline origin.
    pub origin: Point,
    /// Box: advance horizontally, ascender..descender vertically.
    pub bbox: Rect,
    /// Inserted for a horizontal gap, not present in the content stream.
    pub synthetic: bool,
}

/// A run of characters sharing font, size, colour and flags.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    /// Effective size (font size × text-space scale).
    pub size: f32,
    /// [`font_flags`] bits.
    pub flags: u32,
    /// [`char_flags`] bits.
    pub char_flags: u32,
    /// Bidi level (0 for left to right).
    pub bidi: u8,
    /// Base font name without subset prefix, shared between spans.
    pub font: Arc<str>,
    /// sRGB `0xRRGGBB`.
    pub color: u32,
    /// 0..=255.
    pub alpha: u8,
    /// Ascender in em.
    pub ascender: f32,
    /// Descender in em (negative).
    pub descender: f32,
    /// Origin of the first character.
    pub origin: Point,
    /// Union of the characters' boxes.
    pub bbox: Rect,
    /// Range into [`TextPage::chars`].
    pub chars: Range<u32>,
}

/// A line: spans on one baseline and direction.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Range into [`TextPage::spans`].
    pub spans: Range<u32>,
    /// 0 horizontal, 1 vertical.
    pub wmode: u8,
    /// Writing direction as a unit vector in the y-down frame.
    pub dir: Point,
    /// Union of the spans' boxes.
    pub bbox: Rect,
}

/// Image metadata (no pixels in the MVP).
#[derive(Debug, Clone, PartialEq)]
pub struct ImageInfo {
    /// Placement on the page.
    pub bbox: Rect,
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Bits per component.
    pub bpc: u8,
    /// Number of colour components.
    pub colorspace: u8,
    /// Colour-space name, e.g. `DeviceRGB`.
    pub cs_name: String,
    /// Image matrix (a, b, c, d, e, f) in page space.
    pub transform: [f32; 6],
    /// Object number of the image XObject, 0 for inline images.
    pub xref: u32,
}

/// What a block holds.
#[derive(Debug, Clone, PartialEq)]
pub enum BlockKind {
    /// Text lines: range into [`TextPage::lines`].
    Text(Range<u32>),
    /// An image (only with `TEXT_PRESERVE_IMAGES`).
    Image(ImageInfo),
}

/// A block.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// Position in the unsorted block list.
    pub number: u32,
    /// Union of the lines' boxes, or the image placement.
    pub bbox: Rect,
    /// Contents.
    pub kind: BlockKind,
}

/// One page of structured text.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextPage {
    /// Unrotated CropBox width.
    pub width: f32,
    /// Unrotated CropBox height.
    pub height: f32,
    /// Every character, in output order.
    pub chars: Vec<Char>,
    /// Every span.
    pub spans: Vec<Span>,
    /// Every line.
    pub lines: Vec<Line>,
    /// Every block, in content-stream order.
    pub blocks: Vec<Block>,
}

impl TextPage {
    /// The spans `dict` reports for `l`: none when the line's box is empty (the line is left
    /// out), else all but trailing spans whose box is empty (measured).
    pub fn dict_spans(&self, l: &Line) -> Option<&[Span]> {
        if l.bbox.is_empty() {
            return None;
        }
        let spans = &self.spans[l.spans.start as usize..l.spans.end as usize];
        let keep = spans
            .iter()
            .rposition(|s| !s.bbox.is_empty())
            .map_or(0, |i| i + 1);
        Some(&spans[..keep])
    }

    /// The box `dict` reports for a block: [`Rect::EMPTY`] when it has no reported lines.
    pub fn dict_block_bbox(&self, b: &Block) -> Rect {
        match &b.kind {
            BlockKind::Text(r)
                if self.lines[r.start as usize..r.end as usize]
                    .iter()
                    .all(|l| l.bbox.is_empty()) =>
            {
                Rect::EMPTY
            }
            _ => b.bbox,
        }
    }
}
