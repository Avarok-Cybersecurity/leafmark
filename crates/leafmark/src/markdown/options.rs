//! Every classic `to_markdown` parameter (spec 01 §3) with its exact default, in this one place.
//! No other module invents a default: they read an [`Options`] value.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use super::error::Error;
use super::headers::HeaderSource;

/// How header levels are decided (`hdr_info`).
#[derive(Clone)]
pub enum HdrInfo {
    /// `None`: a document-wide font-size scan ([`super::IdentifyHeaders`]) with these parameters.
    Identify {
        /// Sizes up to this value are body text (`body_limit`, default 12).
        body_limit: f32,
        /// At most this many header levels (`max_levels`, 1..=6, default 6).
        max_levels: u8,
    },
    /// `False`: no headers at all.
    Disabled,
    /// Levels from the document outline ([`super::TocHeaders`]).
    Toc,
    /// A caller-supplied source: an `IdentifyHeaders`/`TocHeaders` object or a Python callable.
    Custom(Arc<dyn HeaderSource + Send + Sync>),
}

impl core::fmt::Debug for HdrInfo {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Identify { body_limit, max_levels } => f
                .debug_struct("Identify")
                .field("body_limit", body_limit)
                .field("max_levels", max_levels)
                .finish(),
            Self::Disabled => f.write_str("Disabled"),
            Self::Toc => f.write_str("Toc"),
            Self::Custom(_) => f.write_str("Custom(..)"),
        }
    }
}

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
        Self { left: m, top: m, right: m, bottom: m }
    }

    /// The two-number form `(top, bottom)`.
    pub const fn top_bottom(top: f32, bottom: f32) -> Self {
        Self { left: 0.0, top, right: 0.0, bottom }
    }

    /// The four-number form `(left, top, right, bottom)`.
    pub const fn ltrb(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { left, top, right, bottom }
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

/// The classic `to_markdown` options.
#[derive(Debug, Clone)]
pub struct Options {
    /// `pages`.
    pub pages: PageSelection,
    /// `hdr_info`.
    pub hdr_info: HdrInfo,
    /// `write_images` (needs rendering: phase 2, rejected when true).
    pub write_images: bool,
    /// `embed_images` (needs rendering: phase 2, rejected when true).
    pub embed_images: bool,
    /// `ignore_images`.
    pub ignore_images: bool,
    /// `ignore_graphics`.
    pub ignore_graphics: bool,
    /// `detect_bg_color`.
    pub detect_bg_color: bool,
    /// `image_path`.
    pub image_path: String,
    /// `image_format`.
    pub image_format: String,
    /// `image_size_limit`: images with width or height ≤ this fraction of the page are ignored.
    pub image_size_limit: f32,
    /// `filename`.
    pub filename: Option<String>,
    /// `force_text`.
    pub force_text: bool,
    /// `page_chunks`.
    pub page_chunks: bool,
    /// `page_separators`.
    pub page_separators: bool,
    /// `margins`.
    pub margins: Margins,
    /// `dpi`.
    pub dpi: u32,
    /// `page_width` (reflowable inputs only; ignored for PDF).
    pub page_width: f32,
    /// `page_height` (reflowable inputs only; ignored for PDF).
    pub page_height: Option<f32>,
    /// `table_strategy`.
    pub table_strategy: TableStrategy,
    /// `table_output`.
    pub table_output: TableOutput,
    /// `graphics_limit`: more vector paths than this on a page → all vectors ignored.
    pub graphics_limit: Option<usize>,
    /// `fontsize_limit` (see `docs/design/11-markdown.md`: only the header scan reads it).
    pub fontsize_limit: f32,
    /// `ignore_code`.
    pub ignore_code: bool,
    /// `extract_words` (forces `page_chunks` and `ignore_code`).
    pub extract_words: bool,
    /// `show_progress` (binding concern).
    pub show_progress: bool,
    /// `use_glyphs`: keep glyph numbers for unmappable characters instead of U+FFFD.
    pub use_glyphs: bool,
    /// `ignore_alpha`: include fully transparent text.
    pub ignore_alpha: bool,
}

impl Default for Options {
    /// The classic signature's defaults, verbatim (spec 01 §3).
    fn default() -> Self {
        Self {
            pages: PageSelection::All,
            hdr_info: HdrInfo::Identify { body_limit: 12.0, max_levels: 6 },
            write_images: false,
            embed_images: false,
            ignore_images: false,
            ignore_graphics: false,
            detect_bg_color: true,
            image_path: String::new(),
            image_format: String::from("png"),
            image_size_limit: 0.05,
            filename: None,
            force_text: true,
            page_chunks: false,
            page_separators: false,
            margins: Margins::uniform(0.0),
            dpi: 150,
            page_width: 612.0,
            page_height: None,
            table_strategy: TableStrategy::LinesStrict,
            table_output: TableOutput::Markdown,
            graphics_limit: None,
            fontsize_limit: 3.0,
            ignore_code: false,
            extract_words: false,
            show_progress: false,
            use_glyphs: false,
            ignore_alpha: false,
        }
    }
}

impl Options {
    /// Check the options and apply the documented implications (`extract_words` forces
    /// `page_chunks` and `ignore_code`). Image output needs rendering, which is phase 2.
    pub fn resolve(&self) -> Result<Options, Error> {
        if self.write_images || self.embed_images {
            return Err(Error::Unsupported("write_images/embed_images need page rendering"));
        }
        if let HdrInfo::Identify { max_levels, .. } = self.hdr_info {
            if !(1..=6).contains(&max_levels) {
                return Err(Error::InvalidOption("max_levels must be in 1..=6"));
            }
        }
        if !(0.0..1.0).contains(&self.image_size_limit) {
            return Err(Error::InvalidOption("image_size_limit must be in [0, 1)"));
        }
        let mut o = self.clone();
        if o.extract_words {
            o.page_chunks = true;
            o.ignore_code = true;
        }
        Ok(o)
    }

    /// True when vector graphics take part at all on a page with `n_drawings` paths.
    pub fn vectors_enabled(&self, n_drawings: usize) -> bool {
        !self.ignore_graphics && self.graphics_limit.is_none_or(|lim| n_drawings <= lim)
    }
}
