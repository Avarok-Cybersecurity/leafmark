//! MuPDF.js-shaped `Document` and `Page` (spec 04 §A): the text-extraction subset.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Object};
use leafmark::doc::PageGeom;
use leafmark::exec::Sequential;
use wasm_bindgen::prelude::*;

use crate::js::{rect, set};
use crate::stext::{parse_options, StructuredText};

fn doc_err(e: &leafmark::Error) -> JsError {
    JsError::new(&e.to_string())
}

/// Bytes from a `Uint8Array`, `ArrayBuffer` or Node `Buffer`.
pub fn bytes_of(v: &JsValue) -> Result<Vec<u8>, JsError> {
    if v.is_instance_of::<js_sys::Uint8Array>() || v.is_instance_of::<js_sys::ArrayBuffer>() {
        Ok(js_sys::Uint8Array::new(v).to_vec())
    } else {
        Err(JsError::new("expected a Uint8Array or ArrayBuffer"))
    }
}

/// Opens PDF bytes.
pub fn open(bytes: &JsValue) -> Result<leafmark::Document, JsError> {
    leafmark::Document::from_bytes(bytes_of(bytes)?.into()).map_err(|e| doc_err(&e))
}

/// An open PDF.
#[wasm_bindgen]
pub struct Document {
    inner: Rc<RefCell<leafmark::Document>>,
}

#[wasm_bindgen]
impl Document {
    /// Opens a PDF. `magic` (a MIME type or extension) may only name PDF.
    #[wasm_bindgen(js_name = openDocument)]
    pub fn open_document(
        #[wasm_bindgen(unchecked_param_type = "Uint8Array | ArrayBuffer")] bytes: JsValue,
        magic: Option<String>,
    ) -> Result<Document, JsError> {
        match magic.as_deref().map(str::to_ascii_lowercase).as_deref() {
            None | Some("application/pdf") | Some("pdf") | Some(".pdf") => {}
            Some(other) => {
                return Err(JsError::new(&format!(
                    "leafmark opens PDF documents only, not '{other}'"
                )))
            }
        }
        Ok(Document {
            inner: Rc::new(RefCell::new(open(&bytes)?)),
        })
    }

    /// Number of pages.
    #[wasm_bindgen(js_name = countPages)]
    pub fn count_pages(&self) -> usize {
        self.inner.borrow().page_count()
    }

    /// Page `index` (0-based).
    #[wasm_bindgen(js_name = loadPage)]
    pub fn load_page(&self, index: i32) -> Result<Page, JsError> {
        let doc = self.inner.borrow();
        let i = usize::try_from(index)
            .ok()
            .filter(|&i| i < doc.page_count())
            .ok_or_else(|| JsError::new("page not in document"))?;
        let geom = doc.page_geom(i).map_err(|e| doc_err(&e))?;
        Ok(Page {
            doc: Rc::clone(&self.inner),
            index: i,
            geom,
        })
    }

    /// `format`, `encryption` or `info:Title` … `info:ModDate`; `undefined` when absent.
    #[wasm_bindgen(js_name = getMetaData)]
    pub fn get_meta_data(&self, key: &str) -> Option<String> {
        let m = self.inner.borrow().metadata()?;
        let v = match key {
            "format" => m.format,
            "encryption" => m.encryption?,
            "info:Title" => m.title,
            "info:Author" => m.author,
            "info:Subject" => m.subject,
            "info:Keywords" => m.keywords,
            "info:Creator" => m.creator,
            "info:Producer" => m.producer,
            "info:CreationDate" => m.creation_date,
            "info:ModDate" => m.mod_date,
            "info:Trapped" => m.trapped,
            _ => return None,
        };
        Some(v).filter(|v| !v.is_empty())
    }

    /// The outline as nested `{title, uri, open, down?, page?}` items, or `null`.
    #[wasm_bindgen(js_name = loadOutline, unchecked_return_type = "OutlineItem[] | null")]
    pub fn load_outline(&self) -> Result<JsValue, JsError> {
        let toc = self.inner.borrow().toc().map_err(|e| doc_err(&e))?;
        if toc.is_empty() {
            return Ok(JsValue::NULL);
        }
        let root = Array::new();
        let mut stack: Vec<(u32, Array)> = vec![(0, root.clone())];
        for e in &toc {
            while stack.len() > 1 && stack.last().is_some_and(|(lvl, _)| *lvl >= e.level) {
                stack.pop();
            }
            let item = Object::new();
            set(&item, "title", e.title.as_str())?;
            set(&item, "uri", JsValue::UNDEFINED)?;
            set(&item, "open", false)?;
            if e.dest.page >= 0 {
                set(&item, "page", e.dest.page)?;
            }
            let parent = &stack.last().expect("the root stays on the stack").1;
            parent.push(&item);
            let down = Array::new();
            set(&item, "down", down.clone())?;
            stack.push((e.level, down));
        }
        strip_empty_down(&root)?;
        Ok(root.into())
    }

    /// Whether a password was needed to open the document (stays true after authenticating).
    #[wasm_bindgen(js_name = needsPassword)]
    pub fn needs_password(&self) -> bool {
        self.inner.borrow().needs_pass()
    }

    /// 0 failed, 1 no password needed, 2 user, 4 owner, 6 both.
    #[wasm_bindgen(js_name = authenticatePassword)]
    pub fn authenticate_password(&self, password: &str) -> i32 {
        self.inner.borrow_mut().authenticate(password)
    }

    /// Always true: leafmark opens PDF only.
    #[wasm_bindgen(js_name = isPDF)]
    pub fn is_pdf(&self) -> bool {
        true
    }

    /// `toMarkdown` on this document, without re-reading the bytes.
    #[wasm_bindgen(js_name = toMarkdown)]
    pub fn to_markdown(
        &self,
        #[wasm_bindgen(unchecked_optional_param_type = "MarkdownOptions | null")] options: Option<
            JsValue,
        >,
    ) -> Result<String, JsError> {
        let o = crate::options::parse(options.as_ref())?;
        leafmark::convert::to_markdown(&self.inner.borrow(), &o, &Sequential)
            .map_err(|e| crate::convert_err(&e))
    }
}

fn strip_empty_down(items: &Array) -> Result<(), JsError> {
    for item in items.iter() {
        let key = JsValue::from_str("down");
        let down: Array = js_sys::Reflect::get(&item, &key)
            .map_err(|_| JsError::new("outline item without down"))?
            .into();
        if down.length() == 0 {
            js_sys::Reflect::delete_property(&item.into(), &key)
                .map_err(|_| JsError::new("cannot edit outline item"))?;
        } else {
            strip_empty_down(&down)?;
        }
    }
    Ok(())
}

/// One page.
#[wasm_bindgen]
pub struct Page {
    doc: Rc<RefCell<leafmark::Document>>,
    index: usize,
    geom: PageGeom,
}

#[wasm_bindgen]
impl Page {
    /// `[x0, y0, x1, y1]`: the CropBox after rotation (default) or the MediaBox.
    #[wasm_bindgen(js_name = getBounds, unchecked_return_type = "Rect")]
    pub fn get_bounds(&self, page_box: Option<String>) -> Result<Array, JsError> {
        match page_box.as_deref() {
            None | Some("CropBox") => Ok(rect(self.geom.rect)),
            Some("MediaBox") => Ok(rect(self.geom.mediabox)),
            Some(other) => Err(JsError::new(&format!("unsupported page box: {other}"))),
        }
    }

    /// Structured text with MuPDF.js option-string flags (`"preserve-whitespace,dehyphenate"`).
    #[wasm_bindgen(js_name = toStructuredText)]
    pub fn to_structured_text(&self, options: Option<String>) -> Result<StructuredText, JsError> {
        let opts = parse_options(options.as_deref().unwrap_or(""))?;
        let page = self
            .doc
            .borrow()
            .extract_page(self.index, &opts)
            .map_err(|e| doc_err(&e))?;
        Ok(StructuredText::new(page.text, opts.flags))
    }
}
