//! Graphics and text state (ISO 32000-1 §8.4, §9.3).

use crate::geom::{Matrix, Rect};

/// How the current colour's components are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    /// One component.
    Gray,
    /// Three.
    Rgb,
    /// Four.
    Cmyk,
    /// Tint(s) of a Separation / DeviceN / Indexed / Pattern space: shown as black.
    Other,
}

/// The text state parameters saved with the graphics state.
#[derive(Debug, Clone)]
pub struct TextState {
    pub tc: f32,
    pub tw: f32,
    pub th: f32,
    pub tl: f32,
    /// Index into the page's font list (no shared reference count is touched per `q`).
    pub font: Option<u16>,
    pub size: f32,
    pub rise: f32,
    pub render: u8,
}

/// The graphics state subset extraction needs.
#[derive(Debug, Clone)]
pub struct GState {
    pub ctm: Matrix,
    pub fill_cs: ColorSpace,
    pub stroke_cs: ColorSpace,
    pub fill: u32,
    pub stroke: u32,
    pub fill_alpha: f32,
    pub stroke_alpha: f32,
    pub line_width: f32,
    /// Bounding box of the clip path in page space.
    pub clip: Rect,
    pub text: TextState,
}

impl GState {
    pub fn new(ctm: Matrix, clip: Rect) -> Self {
        Self {
            ctm,
            fill_cs: ColorSpace::Gray,
            stroke_cs: ColorSpace::Gray,
            fill: 0,
            stroke: 0,
            fill_alpha: 1.0,
            stroke_alpha: 1.0,
            line_width: 1.0,
            clip,
            text: TextState {
                tc: 0.0,
                tw: 0.0,
                th: 1.0,
                tl: 0.0,
                font: None,
                size: 0.0,
                rise: 0.0,
                render: 0,
            },
        }
    }
}

fn byte(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32
}

/// sRGB `0xRRGGBB` from components read in `cs`.
pub fn to_rgb(cs: ColorSpace, c: &[f32]) -> u32 {
    let (r, g, b) = match (cs, c) {
        (ColorSpace::Gray, [v, ..]) => return super::gray::gray_to_rgb(*v),
        (ColorSpace::Rgb, [r, g, b, ..]) => (*r, *g, *b),
        (ColorSpace::Cmyk, [c, m, y, k, ..]) => (
            (1.0 - c) * (1.0 - k),
            (1.0 - m) * (1.0 - k),
            (1.0 - y) * (1.0 - k),
        ),
        (ColorSpace::Other, [t]) => (1.0 - t, 1.0 - t, 1.0 - t),
        (_, [v]) => (*v, *v, *v),
        (_, [r, g, b]) => (*r, *g, *b),
        (_, [c, m, y, k]) => (
            (1.0 - c) * (1.0 - k),
            (1.0 - m) * (1.0 - k),
            (1.0 - y) * (1.0 - k),
        ),
        _ => (0.0, 0.0, 0.0),
    };
    byte(r) << 16 | byte(g) << 8 | byte(b)
}

/// Device colour space from a name; `None` for a resource-named space.
pub fn device_space(name: &[u8]) -> Option<ColorSpace> {
    Some(match name {
        b"DeviceGray" | b"G" | b"CalGray" => ColorSpace::Gray,
        b"DeviceRGB" | b"RGB" | b"CalRGB" | b"Lab" => ColorSpace::Rgb,
        b"DeviceCMYK" | b"CMYK" => ColorSpace::Cmyk,
        b"Pattern" => ColorSpace::Other,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(to_rgb(ColorSpace::Rgb, &[1.0, 0.5, 0.0]), 0xff8000);
        assert_eq!(to_rgb(ColorSpace::Gray, &[1.0]), 0xffffff);
        assert_eq!(to_rgb(ColorSpace::Gray, &[0.5]), 0x7f807f);
        assert_eq!(to_rgb(ColorSpace::Cmyk, &[0.0, 0.0, 0.0, 1.0]), 0);
        assert_eq!(device_space(b"DeviceCMYK"), Some(ColorSpace::Cmyk));
    }
}
