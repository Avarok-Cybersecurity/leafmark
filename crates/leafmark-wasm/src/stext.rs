//! `Page.toStructuredText(options)` (spec 04 §A): the option string and `StructuredText` with
//! `asText()` and `asJSON(scale)` in MuPDF.js's documented JSON shape.

use js_sys::{Array, Object};
use leafmark::geom::Rect;
use leafmark::options::flags as F;
use leafmark::stext::{self, model::font_flags, BlockKind, TextPage};
use leafmark::ExtractOptions;
use wasm_bindgen::prelude::*;

use crate::js::{num, set, xywh};

/// MuPDF.js option names → `TEXT_*` bits (spec 03 §6.1).
const FLAG_NAMES: [(&str, u32); 21] = [
    ("preserve-ligatures", F::TEXT_PRESERVE_LIGATURES),
    ("preserve-whitespace", F::TEXT_PRESERVE_WHITESPACE),
    ("preserve-images", F::TEXT_PRESERVE_IMAGES),
    ("inhibit-spaces", F::TEXT_INHIBIT_SPACES),
    ("dehyphenate", F::TEXT_DEHYPHENATE),
    ("preserve-spans", F::TEXT_PRESERVE_SPANS),
    ("clip", F::TEXT_CLIP),
    (
        "use-cid-for-unknown-unicode",
        F::TEXT_CID_FOR_UNKNOWN_UNICODE,
    ),
    ("structured", F::TEXT_COLLECT_STRUCTURE),
    ("accurate-bboxes", F::TEXT_ACCURATE_BBOXES),
    ("vectors", F::TEXT_COLLECT_VECTORS),
    ("ignore-actualtext", F::TEXT_IGNORE_ACTUALTEXT),
    ("segment", F::TEXT_SEGMENT),
    ("paragraph-break", F::TEXT_PARAGRAPH_BREAK),
    ("table-hunt", F::TEXT_TABLE_HUNT),
    ("collect-styles", F::TEXT_COLLECT_STYLES),
    (
        "use-gid-for-unknown-unicode",
        F::TEXT_USE_GID_FOR_UNKNOWN_UNICODE,
    ),
    ("accurate-ascenders", F::TEXT_ACCURATE_ASCENDERS),
    ("accurate-side-bearings", F::TEXT_ACCURATE_SIDE_BEARINGS),
    ("lazy-vectors", F::TEXT_LAZY_VECTORS),
    ("fuzzy-vectors", F::TEXT_FUZZY_VECTORS),
];

fn truth(key: &str, v: &str) -> Result<bool, JsError> {
    match v.to_ascii_lowercase().as_str() {
        "" | "true" | "yes" | "on" | "enable" | "1" => Ok(true),
        "false" | "no" | "off" | "disable" | "0" => Ok(false),
        _ => Err(JsError::new(&format!(
            "option {key}: '{v}' is not a boolean"
        ))),
    }
}

/// `key[=value]` pairs separated by commas; values may be quoted with `"` or `'`.
fn pairs(s: &str) -> Result<Vec<(String, String)>, JsError> {
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        let end = rest.find(['=', ',']).unwrap_or(rest.len());
        let key = rest[..end].trim().to_owned();
        rest = &rest[end..];
        let mut value = String::new();
        if let Some(r) = rest.strip_prefix('=') {
            match r.chars().next() {
                Some(q @ ('"' | '\'')) => {
                    let body = &r[1..];
                    let close = body
                        .find(q)
                        .ok_or_else(|| JsError::new("unterminated quote in options"))?;
                    value = body[..close].to_owned();
                    rest = &body[close + 1..];
                    if !(rest.is_empty() || rest.starts_with(',')) {
                        return Err(JsError::new("expected ',' after a quoted option value"));
                    }
                }
                _ => {
                    let e = r.find(',').unwrap_or(r.len());
                    value = r[..e].trim().to_owned();
                    rest = &r[e..];
                }
            }
        }
        rest = rest.strip_prefix(',').unwrap_or(rest);
        if !key.is_empty() {
            out.push((key, value));
        }
    }
    Ok(out)
}

fn clip_rect(v: &str) -> Result<Rect, JsError> {
    let n: Vec<f32> = v.split(':').filter_map(|x| x.trim().parse().ok()).collect();
    match n[..] {
        [x0, y0, x1, y1] => Ok(Rect::new(x0, y0, x1, y1)),
        _ => Err(JsError::new("option clip-rect must be x0:y0:x1:y1")),
    }
}

/// Parses an option string; an empty string sets no flags (MuPDF's option-string semantics).
pub fn parse_options(options: &str) -> Result<ExtractOptions, JsError> {
    let mut flags = 0u32;
    let mut clip = None;
    for (key, value) in pairs(options)? {
        if key == "clip-rect" {
            clip = Some(clip_rect(&value)?);
            flags |= F::TEXT_CLIP_RECT;
            continue;
        }
        let bit = FLAG_NAMES
            .iter()
            .find(|(n, _)| *n == key)
            .map(|&(_, b)| b)
            .ok_or_else(|| JsError::new(&format!("unknown structured-text option: {key}")))?;
        if truth(&key, &value)? {
            flags |= bit;
        } else {
            flags &= !bit;
        }
    }
    Ok(ExtractOptions {
        flags,
        clip,
        drawings: false,
        links: false,
    })
}

/// A page's structured text.
#[wasm_bindgen]
pub struct StructuredText {
    page: TextPage,
    dehyphenate: bool,
}

impl StructuredText {
    /// Wraps an extracted page.
    pub fn new(page: TextPage, flags: u32) -> Self {
        Self {
            page,
            dehyphenate: flags & F::TEXT_DEHYPHENATE != 0,
        }
    }
}

fn family(flags: u32) -> &'static str {
    if flags & font_flags::MONOSPACED != 0 {
        "monospace"
    } else if flags & font_flags::SERIF != 0 {
        "serif"
    } else {
        "sans-serif"
    }
}

#[wasm_bindgen]
impl StructuredText {
    /// Plain text: every line ends with a newline.
    #[wasm_bindgen(js_name = asText)]
    pub fn as_text(&self) -> String {
        stext::text(&self.page, self.dehyphenate, false)
    }

    /// MuPDF.js JSON: blocks → lines with `{x, y, w, h}` boxes, coordinates times `scale`.
    #[wasm_bindgen(js_name = asJSON)]
    pub fn as_json(&self, scale: Option<f32>) -> Result<String, JsError> {
        let s = scale.unwrap_or(1.0);
        let p = &self.page;
        let blocks = Array::new();
        for b in &p.blocks {
            let bo = Object::new();
            let lines = Array::new();
            match &b.kind {
                BlockKind::Text(r) => {
                    set(&bo, "type", "text")?;
                    set(&bo, "bbox", xywh(b.bbox, s)?)?;
                    for l in &p.lines[r.start as usize..r.end as usize] {
                        let first = &p.spans[l.spans.start as usize];
                        let font = Object::new();
                        set(&font, "name", &*first.font)?;
                        set(&font, "family", family(first.flags))?;
                        let bold = first.flags & font_flags::BOLD != 0;
                        set(&font, "weight", if bold { "bold" } else { "normal" })?;
                        let italic = first.flags & font_flags::ITALIC != 0;
                        set(&font, "style", if italic { "italic" } else { "normal" })?;
                        set(&font, "size", num(first.size * s))?;
                        let lo = Object::new();
                        set(&lo, "wmode", l.wmode)?;
                        set(&lo, "bbox", xywh(l.bbox, s)?)?;
                        set(&lo, "font", font)?;
                        set(&lo, "x", num(first.origin.x * s))?;
                        set(&lo, "y", num(first.origin.y * s))?;
                        let text: String = p.spans[l.spans.start as usize..l.spans.end as usize]
                            .iter()
                            .map(|sp| leafmark::api::span_text(p, sp))
                            .collect();
                        set(&lo, "text", text)?;
                        lines.push(&lo);
                    }
                    set(&bo, "lines", lines)?;
                }
                BlockKind::Image(_) => {
                    set(&bo, "type", "image")?;
                    set(&bo, "bbox", xywh(b.bbox, s)?)?;
                }
            }
            blocks.push(&bo);
        }
        let root = Object::new();
        set(&root, "blocks", blocks)?;
        js_sys::JSON::stringify(&root)
            .map(String::from)
            .map_err(|_| JsError::new("cannot serialise structured text"))
    }
}
