//! `@avarok/leafmark`: leafmark for JavaScript (`wasm32-unknown-unknown`, single-threaded).
//! `toMarkdown` / `toMarkdownChunks` are pymupdf4llm's classic `to_markdown` with camelCase
//! options; `Document` / `Page` / `StructuredText` follow MuPDF.js's names (spec 04).

#![forbid(unsafe_code)]

mod chunks;
mod document;
mod js;
mod options;
mod stext;

use js_sys::Array;
use leafmark::convert::{self, ConvertError};
use leafmark::exec::Sequential;
use leafmark::markdown;
use wasm_bindgen::prelude::*;

pub use document::{Document, Page};
pub use stext::StructuredText;

#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &str = r#"
/** `[x0, y0, x1, y1]` in points, top-left origin, y downwards. */
export type Rect = [number, number, number, number];

/** pymupdf4llm `to_markdown` keywords in camelCase. Omitted keys keep pymupdf4llm's defaults; unknown keys throw. */
export interface MarkdownOptions {
  pages?: number[] | null;
  hdrInfo?: null | boolean | "toc" | { bodyLimit?: number; maxLevels?: number };
  writeImages?: false;
  embedImages?: false;
  ignoreImages?: boolean;
  ignoreGraphics?: boolean;
  detectBgColor?: boolean;
  imagePath?: string;
  imageFormat?: string;
  imageSizeLimit?: number;
  filename?: string | null;
  forceText?: boolean;
  pageSeparators?: boolean;
  margins?: number | [number] | [number, number] | [number, number, number, number];
  dpi?: number;
  pageWidth?: number;
  pageHeight?: number | null;
  tableStrategy?: "lines_strict" | "lines" | null;
  tableOutput?: "markdown" | "html";
  graphicsLimit?: number | null;
  fontsizeLimit?: number;
  ignoreCode?: boolean;
  extractWords?: boolean;
  useGlyphs?: boolean;
  ignoreAlpha?: boolean;
}

export interface ChunkMetadata {
  format?: string; title?: string; author?: string; subject?: string; keywords?: string;
  creator?: string; producer?: string; creationDate?: string; modDate?: string; trapped?: string;
  encryption?: string | null; pageCount: number; page: number;
}

/** One page of `toMarkdownChunks` (pymupdf4llm `page_chunks`, camelCase keys). */
export interface PageChunk {
  metadata: ChunkMetadata;
  tocItems: [number, string, number][];
  tables: { bbox: Rect; rows: number; columns: number }[];
  images: { number: number; bbox: Rect; transform: number[]; width: number; height: number; colorspace: number; csName: string; bpc: number }[];
  graphics: Rect[];
  text: string;
  words: [number, number, number, number, string, number, number, number][];
}

export interface OutlineItem { title: string | undefined; uri: string | undefined; open: boolean; down?: OutlineItem[]; page?: number }
"#;

/// A conversion error as a JS `Error` with the core's message.
pub(crate) fn convert_err(e: &ConvertError) -> JsError {
    match e {
        ConvertError::Markdown(markdown::Error::Unsupported(m)) => JsError::new(&format!(
            "{m}, which leafmark adds in phase 2; leave writeImages and embedImages false"
        )),
        other => JsError::new(&other.to_string()),
    }
}

/// pymupdf4llm's classic `to_markdown` as one string.
#[wasm_bindgen(js_name = toMarkdown)]
pub fn to_markdown(
    #[wasm_bindgen(unchecked_param_type = "Uint8Array | ArrayBuffer")] bytes: JsValue,
    #[wasm_bindgen(unchecked_optional_param_type = "MarkdownOptions | null")] options: Option<
        JsValue,
    >,
) -> Result<String, JsError> {
    let o = options::parse(options.as_ref())?;
    let doc = document::open(&bytes)?;
    convert::to_markdown(&doc, &o, &Sequential).map_err(|e| convert_err(&e))
}

/// `to_markdown(..., page_chunks=True)`: one object per selected page.
#[wasm_bindgen(js_name = toMarkdownChunks, unchecked_return_type = "PageChunk[]")]
pub fn to_markdown_chunks(
    #[wasm_bindgen(unchecked_param_type = "Uint8Array | ArrayBuffer")] bytes: JsValue,
    #[wasm_bindgen(unchecked_optional_param_type = "MarkdownOptions | null")] options: Option<
        JsValue,
    >,
) -> Result<Array, JsError> {
    let o = options::parse(options.as_ref())?;
    let doc = document::open(&bytes)?;
    let list = convert::to_page_chunks(&doc, &o, &Sequential).map_err(|e| convert_err(&e))?;
    let meta = chunks::metadata(doc.metadata().as_ref(), doc.page_count())?;
    list.iter()
        .map(|c| chunks::chunk(&meta, c).map(JsValue::from))
        .collect()
}

/// The package version (the workspace version).
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}
