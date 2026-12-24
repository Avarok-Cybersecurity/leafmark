//! `options` objects (camelCase) → [`markdown::Options`]. Absent keys keep
//! `markdown::Options::default()` (the one table of defaults); unknown keys are refused with an
//! error naming them, so a typo never silently falls back to a default.

use js_sys::{Array, Object};
use leafmark::markdown::{HdrInfo, Margins, Options, PageSelection, TableOutput, TableStrategy};
use wasm_bindgen::{JsCast, JsError, JsValue};

/// Every accepted key, in the order of pymupdf4llm's signature.
pub const KEYS: [&str; 25] = [
    "pages",
    "hdrInfo",
    "writeImages",
    "embedImages",
    "ignoreImages",
    "ignoreGraphics",
    "detectBgColor",
    "imagePath",
    "imageFormat",
    "imageSizeLimit",
    "filename",
    "forceText",
    "pageSeparators",
    "margins",
    "dpi",
    "pageWidth",
    "pageHeight",
    "tableStrategy",
    "tableOutput",
    "graphicsLimit",
    "fontsizeLimit",
    "ignoreCode",
    "extractWords",
    "useGlyphs",
    "ignoreAlpha",
];

fn err(key: &str, what: &str) -> JsError {
    JsError::new(&format!("option {key} must be {what}"))
}

fn boolean(key: &str, v: &JsValue) -> Result<bool, JsError> {
    v.as_bool().ok_or_else(|| err(key, "a boolean"))
}

fn number(key: &str, v: &JsValue) -> Result<f32, JsError> {
    v.as_f64()
        .filter(|x| x.is_finite())
        .map(|x| x as f32)
        .ok_or_else(|| err(key, "a finite number"))
}

fn integer(key: &str, v: &JsValue) -> Result<i64, JsError> {
    v.as_f64()
        .filter(|x| x.fract() == 0.0 && x.abs() < 9.0e15)
        .map(|x| x as i64)
        .ok_or_else(|| err(key, "an integer"))
}

fn unsigned<T: TryFrom<i64>>(key: &str, v: &JsValue) -> Result<T, JsError> {
    T::try_from(integer(key, v)?).map_err(|_| err(key, "a non-negative integer"))
}

fn string(key: &str, v: &JsValue) -> Result<String, JsError> {
    v.as_string().ok_or_else(|| err(key, "a string"))
}

fn nullable<T>(
    v: &JsValue,
    f: impl FnOnce(&JsValue) -> Result<T, JsError>,
) -> Result<Option<T>, JsError> {
    if v.is_null() {
        Ok(None)
    } else {
        f(v).map(Some)
    }
}

fn pages(v: &JsValue) -> Result<PageSelection, JsError> {
    if v.is_null() {
        return Ok(PageSelection::All);
    }
    let arr = v
        .dyn_ref::<Array>()
        .ok_or_else(|| err("pages", "an array of integers or null"))?;
    arr.iter()
        .map(|p| integer("pages", &p))
        .collect::<Result<_, _>>()
        .map(PageSelection::List)
}

fn margins(v: &JsValue) -> Result<Margins, JsError> {
    let values: Vec<f32> = match v.dyn_ref::<Array>() {
        Some(a) => a
            .iter()
            .map(|x| number("margins", &x))
            .collect::<Result<_, _>>()?,
        None => vec![number("margins", v)?],
    };
    Margins::from_values(&values).map_err(|_| err("margins", "one, two or four numbers"))
}

fn hdr_info(v: &JsValue) -> Result<HdrInfo, JsError> {
    let default = Options::default().hdr_info;
    if v.is_null() || v.as_bool() == Some(true) {
        return Ok(default);
    }
    if v.as_bool() == Some(false) {
        return Ok(HdrInfo::Disabled);
    }
    if v.as_string().as_deref() == Some("toc") {
        return Ok(HdrInfo::Toc);
    }
    let what = "null, true, false, \"toc\" or { bodyLimit?, maxLevels? }";
    let obj = v.dyn_ref::<Object>().ok_or_else(|| err("hdrInfo", what))?;
    let HdrInfo::Identify {
        mut body_limit,
        mut max_levels,
    } = default
    else {
        return Err(JsError::new(
            "markdown::Options::default() must use the size scan",
        ));
    };
    for key in Object::keys(obj).iter().filter_map(|k| k.as_string()) {
        let value = js_sys::Reflect::get(obj, &JsValue::from_str(&key)).unwrap_or_default();
        match key.as_str() {
            "bodyLimit" => body_limit = number("hdrInfo.bodyLimit", &value)?,
            "maxLevels" => max_levels = unsigned("hdrInfo.maxLevels", &value)?,
            other => return Err(JsError::new(&format!("unknown hdrInfo option: {other}"))),
        }
    }
    Ok(HdrInfo::Identify {
        body_limit,
        max_levels,
    })
}

fn apply(o: &mut Options, key: &str, v: &JsValue) -> Result<(), JsError> {
    match key {
        "pages" => o.pages = pages(v)?,
        "hdrInfo" => o.hdr_info = hdr_info(v)?,
        "writeImages" => o.write_images = boolean(key, v)?,
        "embedImages" => o.embed_images = boolean(key, v)?,
        "ignoreImages" => o.ignore_images = boolean(key, v)?,
        "ignoreGraphics" => o.ignore_graphics = boolean(key, v)?,
        "detectBgColor" => o.detect_bg_color = boolean(key, v)?,
        "imagePath" => o.image_path = string(key, v)?,
        "imageFormat" => o.image_format = string(key, v)?,
        "imageSizeLimit" => o.image_size_limit = number(key, v)?,
        "filename" => o.filename = nullable(v, |v| string(key, v))?,
        "forceText" => o.force_text = boolean(key, v)?,
        "pageSeparators" => o.page_separators = boolean(key, v)?,
        "margins" => o.margins = margins(v)?,
        "dpi" => o.dpi = unsigned(key, v)?,
        "pageWidth" => o.page_width = number(key, v)?,
        "pageHeight" => o.page_height = nullable(v, |v| number(key, v))?,
        "tableStrategy" => {
            o.table_strategy = match nullable(v, |v| string(key, v))?.as_deref() {
                None => TableStrategy::Disabled,
                Some("lines_strict") => TableStrategy::LinesStrict,
                Some("lines") => TableStrategy::Lines,
                Some(_) => return Err(err(key, "\"lines_strict\", \"lines\" or null")),
            }
        }
        "tableOutput" => {
            o.table_output = match string(key, v)?.as_str() {
                "markdown" => TableOutput::Markdown,
                "html" => TableOutput::Html,
                _ => return Err(err(key, "\"markdown\" or \"html\"")),
            }
        }
        "graphicsLimit" => o.graphics_limit = nullable(v, |v| unsigned(key, v))?,
        "fontsizeLimit" => o.fontsize_limit = number(key, v)?,
        "ignoreCode" => o.ignore_code = boolean(key, v)?,
        "extractWords" => o.extract_words = boolean(key, v)?,
        "useGlyphs" => o.use_glyphs = boolean(key, v)?,
        "ignoreAlpha" => o.ignore_alpha = boolean(key, v)?,
        _ => unreachable!("apply is only called for KEYS"),
    }
    Ok(())
}

/// Reads `options` (absent, `undefined`, `null` or a plain object).
pub fn parse(options: Option<&JsValue>) -> Result<Options, JsError> {
    let mut o = Options::default();
    let Some(options) = options.filter(|v| !v.is_undefined() && !v.is_null()) else {
        return Ok(o);
    };
    let obj = options
        .dyn_ref::<Object>()
        .filter(|_| !Array::is_array(options))
        .ok_or_else(|| JsError::new("options must be an object"))?;
    let keys: Vec<String> = Object::keys(obj)
        .iter()
        .filter_map(|k| k.as_string())
        .collect();
    let unknown: Vec<&str> = keys
        .iter()
        .map(String::as_str)
        .filter(|k| !KEYS.contains(k))
        .collect();
    if !unknown.is_empty() {
        return Err(JsError::new(&format!(
            "unknown option(s): {} (accepted: {})",
            unknown.join(", "),
            KEYS.join(", ")
        )));
    }
    for key in &keys {
        let v = js_sys::Reflect::get(obj, &JsValue::from_str(key)).unwrap_or_default();
        if !v.is_undefined() {
            apply(&mut o, key, &v)?;
        }
    }
    Ok(o)
}
