//! Extraction flags with PyMuPDF's names and values (spec 03 §6.1) and the per-mode defaults.
//! This module is the single place where option defaults live (PCND).

use crate::geom::Rect;

/// `TEXT_*` flag constants.
pub mod flags {
    #![allow(missing_docs)]
    pub const TEXT_PRESERVE_LIGATURES: u32 = 1;
    pub const TEXT_PRESERVE_WHITESPACE: u32 = 2;
    pub const TEXT_PRESERVE_IMAGES: u32 = 4;
    pub const TEXT_INHIBIT_SPACES: u32 = 8;
    pub const TEXT_DEHYPHENATE: u32 = 16;
    pub const TEXT_PRESERVE_SPANS: u32 = 32;
    pub const TEXT_CLIP: u32 = 64;
    pub const TEXT_MEDIABOX_CLIP: u32 = 64;
    pub const TEXT_CID_FOR_UNKNOWN_UNICODE: u32 = 128;
    pub const TEXT_USE_CID_FOR_UNKNOWN_UNICODE: u32 = 128;
    pub const TEXT_COLLECT_STRUCTURE: u32 = 256;
    pub const TEXT_ACCURATE_BBOXES: u32 = 512;
    pub const TEXT_COLLECT_VECTORS: u32 = 1024;
    pub const TEXT_IGNORE_ACTUALTEXT: u32 = 2048;
    pub const TEXT_SEGMENT: u32 = 4096;
    pub const TEXT_STEXT_SEGMENT: u32 = 4096;
    pub const TEXT_PARAGRAPH_BREAK: u32 = 8192;
    pub const TEXT_TABLE_HUNT: u32 = 16384;
    pub const TEXT_COLLECT_STYLES: u32 = 32768;
    pub const TEXT_USE_GID_FOR_UNKNOWN_UNICODE: u32 = 65536;
    pub const TEXT_CLIP_RECT: u32 = 131072;
    pub const TEXT_ACCURATE_ASCENDERS: u32 = 262144;
    pub const TEXT_ACCURATE_SIDE_BEARINGS: u32 = 524288;
    pub const TEXT_LAZY_VECTORS: u32 = 1048576;
    pub const TEXT_FUZZY_VECTORS: u32 = 2097152;

    /// Default for `text`, `words`, `blocks`, `xml`.
    pub const TEXTFLAGS_TEXT: u32 = 195;
    /// Same as [`TEXTFLAGS_TEXT`].
    pub const TEXTFLAGS_WORDS: u32 = 195;
    /// Same as [`TEXTFLAGS_TEXT`].
    pub const TEXTFLAGS_BLOCKS: u32 = 195;
    /// Default for `dict`, `json`, `html`, `xhtml`.
    pub const TEXTFLAGS_DICT: u32 = 199;
    /// Same as [`TEXTFLAGS_DICT`].
    pub const TEXTFLAGS_RAWDICT: u32 = 199;
    /// Default for `search_for`.
    pub const TEXTFLAGS_SEARCH: u32 = 210;
}

/// A `get_text` output mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `"text"`.
    Text,
    /// `"words"`.
    Words,
    /// `"blocks"`.
    Blocks,
    /// `"dict"` / `"json"`.
    Dict,
    /// `"rawdict"` / `"rawjson"`.
    RawDict,
}

impl Mode {
    /// PyMuPDF's default flags for this mode (`flags=None`).
    pub const fn default_flags(self) -> u32 {
        match self {
            Mode::Text | Mode::Words | Mode::Blocks => flags::TEXTFLAGS_TEXT,
            Mode::Dict | Mode::RawDict => flags::TEXTFLAGS_DICT,
        }
    }
}

/// What to extract from a page. Every field is required: callers state each choice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtractOptions {
    /// `TEXT_*` bits.
    pub flags: u32,
    /// `clip=` rectangle in page coordinates.
    pub clip: Option<Rect>,
    /// Collect vector drawings (for table detection).
    pub drawings: bool,
    /// Collect link annotations.
    pub links: bool,
}

impl ExtractOptions {
    /// PyMuPDF's `get_text(mode)` with `flags=None`, no clip, no vectors or links.
    pub const fn for_mode(mode: Mode) -> Self {
        Self {
            flags: mode.default_flags(),
            clip: None,
            drawings: false,
            links: false,
        }
    }

    /// True when `bit` is set.
    pub const fn has(&self, bit: u32) -> bool {
        self.flags & bit != 0
    }
}
