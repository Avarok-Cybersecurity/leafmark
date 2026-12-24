//! `toMarkdownChunks` results: pymupdf4llm's `page_chunks` dicts (spec 01 §5.1) as plain JS
//! objects with camelCase keys in the same order.

use js_sys::{Array, Object};
use leafmark::markdown::PageChunk;
use leafmark::Metadata;
use wasm_bindgen::{JsError, JsValue};

use crate::js::{numbers, rect, set, toc_entry};

/// `metadata` without the per-page `page`.
pub fn metadata(m: Option<&Metadata>, page_count: usize) -> Result<Object, JsError> {
    let o = Object::new();
    if let Some(m) = m {
        for (k, v) in [
            ("format", &m.format),
            ("title", &m.title),
            ("author", &m.author),
            ("subject", &m.subject),
            ("keywords", &m.keywords),
            ("creator", &m.creator),
            ("producer", &m.producer),
            ("creationDate", &m.creation_date),
            ("modDate", &m.mod_date),
            ("trapped", &m.trapped),
        ] {
            set(&o, k, v.as_str())?;
        }
        set(
            &o,
            "encryption",
            m.encryption
                .as_deref()
                .map_or(JsValue::NULL, JsValue::from_str),
        )?;
    }
    set(&o, "pageCount", page_count as f64)?;
    Ok(o)
}

/// One chunk.
pub fn chunk(meta: &Object, c: &PageChunk) -> Result<Object, JsError> {
    let o = Object::new();
    let m = Object::assign(&Object::new(), meta);
    set(&m, "page", c.page)?;
    set(&o, "metadata", m)?;
    let toc: Array = c
        .toc_items
        .iter()
        .map(|e| JsValue::from(toc_entry(e.level, &e.title, e.page)))
        .collect();
    set(&o, "tocItems", toc)?;
    let tables = Array::new();
    for t in &c.tables {
        let to = Object::new();
        set(&to, "bbox", rect(t.bbox))?;
        set(&to, "rows", t.rows as f64)?;
        set(&to, "columns", t.columns as f64)?;
        tables.push(&to);
    }
    set(&o, "tables", tables)?;
    let images = Array::new();
    for (number, i) in c.images.iter().enumerate() {
        let io = Object::new();
        set(&io, "number", number as f64)?;
        set(&io, "bbox", rect(i.bbox))?;
        set(&io, "transform", numbers(&i.transform))?;
        set(&io, "width", i.width)?;
        set(&io, "height", i.height)?;
        set(&io, "colorspace", i.colorspace)?;
        set(&io, "csName", i.cs_name.as_str())?;
        set(&io, "bpc", i.bpc)?;
        images.push(&io);
    }
    set(&o, "images", images)?;
    let graphics: Array = c.graphics.iter().map(|&r| JsValue::from(rect(r))).collect();
    set(&o, "graphics", graphics)?;
    set(&o, "text", c.text.as_str())?;
    let words = Array::new();
    for w in &c.words {
        let a = numbers(&[w.bbox.x0, w.bbox.y0, w.bbox.x1, w.bbox.y1]);
        a.push(&JsValue::from_str(&w.text));
        for n in [w.block_no, w.line_no, w.word_no] {
            a.push(&JsValue::from(n));
        }
        words.push(&a);
    }
    set(&o, "words", words)?;
    Ok(o)
}
