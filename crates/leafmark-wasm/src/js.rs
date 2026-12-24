//! Small helpers for building plain JavaScript values without serde.

use js_sys::{Array, Object, Reflect};
use wasm_bindgen::{JsError, JsValue};

/// A single-precision value as a JS number with its shortest decimal form (`46.32`, not
/// `46.31999969482422`).
pub fn num(v: f32) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    v.to_string().parse().unwrap_or(f64::from(v))
}

/// Sets `obj[key] = value`.
pub fn set(obj: &Object, key: &str, value: impl Into<JsValue>) -> Result<(), JsError> {
    Reflect::set(obj, &JsValue::from_str(key), &value.into())
        .map(|_| ())
        .map_err(|_| JsError::new(&format!("cannot set property {key}")))
}

/// `[x0, y0, x1, y1]`, MuPDF.js's `Rect`.
pub fn rect(r: leafmark::geom::Rect) -> Array {
    numbers(&[r.x0, r.y0, r.x1, r.y1])
}

/// An array of numbers.
pub fn numbers(v: &[f32]) -> Array {
    v.iter().map(|&x| JsValue::from_f64(num(x))).collect()
}

/// `[level, title, page]` outline entry.
pub fn toc_entry(level: u8, title: &str, page: i64) -> Array {
    let a = Array::new();
    a.push(&JsValue::from(level));
    a.push(&JsValue::from_str(title));
    a.push(&JsValue::from_f64(page as f64));
    a
}

/// `{x, y, w, h}`, MuPDF.js's JSON box.
pub fn xywh(r: leafmark::geom::Rect, scale: f32) -> Result<Object, JsError> {
    let o = Object::new();
    set(&o, "x", num(r.x0 * scale))?;
    set(&o, "y", num(r.y0 * scale))?;
    set(&o, "w", num((r.x1 - r.x0) * scale))?;
    set(&o, "h", num((r.y1 - r.y0) * scale))?;
    Ok(o)
}
