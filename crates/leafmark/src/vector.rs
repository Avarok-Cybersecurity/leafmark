//! Vector graphics kept for table detection and graphics clustering (spec 02 A6, A7; 03 §8).

use alloc::vec::Vec;

use crate::geom::{Point, Rect};

/// One segment of a path, in page space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    /// A straight line.
    Line(Point, Point),
    /// An axis-aligned rectangle (`re`, or a closed four-point path that is one).
    Rect(Rect),
    /// A cubic Bézier: start, two controls, end.
    Curve(Point, Point, Point, Point),
}

/// A painted path.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    /// Union of the segments, widened by half the stroke width when stroked.
    pub bbox: Rect,
    /// Fill colour as sRGB `0xRRGGBB`, when filled.
    pub fill: Option<u32>,
    /// Stroke colour as sRGB `0xRRGGBB`, when stroked.
    pub stroke: Option<u32>,
    /// Fill opacity 0..=1.
    pub fill_opacity: f32,
    /// Stroke opacity 0..=1.
    pub stroke_opacity: f32,
    /// Line width in page units.
    pub width: f32,
    /// The path closed itself.
    pub closed: bool,
    /// Segments in drawing order.
    pub items: Vec<Segment>,
}

/// A link annotation.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// Hot area.
    pub from: Rect,
    /// URI target.
    pub uri: Option<alloc::string::String>,
    /// 0-based target page.
    pub page: Option<u32>,
}
