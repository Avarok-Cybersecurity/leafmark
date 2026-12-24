//! The displayed (rotated) page frame. The page model is in the unrotated frame; reading order,
//! margins and the "horizontal left-to-right only" rule (spec 02 A9.1) use the displayed one.

use crate::geom::{Point, Rect};

/// Maps unrotated page coordinates to the displayed page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Quarter turns clockwise (0..=3).
    quarter: u8,
    /// Unrotated width.
    w: f32,
    /// Unrotated height.
    h: f32,
}

/// Absolute value without `std`.
pub fn fabs(x: f32) -> f32 {
    if x < 0.0 {
        -x
    } else {
        x
    }
}

impl Frame {
    /// A frame for a page of unrotated size `w × h` and `/Rotate` `rotation` degrees.
    pub fn new(w: f32, h: f32, rotation: i32) -> Self {
        let quarter = (rotation.rem_euclid(360) / 90) as u8;
        Self { quarter, w, h }
    }

    /// The displayed page rectangle.
    pub fn page_rect(&self) -> Rect {
        if self.quarter % 2 == 1 {
            Rect::new(0.0, 0.0, self.h, self.w)
        } else {
            Rect::new(0.0, 0.0, self.w, self.h)
        }
    }

    /// A point in the displayed frame.
    pub fn point(&self, p: Point) -> Point {
        let (x, y) = (p.x, p.y);
        let (x, y) = match self.quarter {
            1 => (self.h - y, x),
            2 => (self.w - x, self.h - y),
            3 => (y, self.w - x),
            _ => (x, y),
        };
        Point { x, y }
    }

    /// A rectangle in the displayed frame.
    pub fn rect(&self, r: &Rect) -> Rect {
        if self.quarter == 0 {
            return *r;
        }
        let a = self.point(Point { x: r.x0, y: r.y0 });
        let b = self.point(Point { x: r.x1, y: r.y1 });
        Rect::new(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
    }

    /// A direction vector in the displayed frame.
    pub fn dir(&self, d: Point) -> Point {
        let (x, y) = match self.quarter {
            1 => (-d.y, d.x),
            2 => (-d.x, -d.y),
            3 => (d.y, -d.x),
            _ => (d.x, d.y),
        };
        Point { x, y }
    }

    /// A9.1: only text running left to right on the displayed page is output.
    pub fn is_horizontal_ltr(&self, wmode: u8, dir: Point) -> bool {
        let d = self.dir(dir);
        wmode == 0 && d.x > 0.0 && fabs(d.y) <= 1e-3 * d.x.max(1e-6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: Point = Point { x: 1.0, y: 0.0 };

    #[test]
    fn only_text_cancelling_the_page_rotation_is_horizontal() {
        let up = Point { x: 0.0, y: -1.0 };
        let left = Point { x: -1.0, y: 0.0 };
        let down = Point { x: 0.0, y: 1.0 };
        assert!(Frame::new(612.0, 792.0, 0).is_horizontal_ltr(0, RIGHT));
        assert!(!Frame::new(612.0, 792.0, 0).is_horizontal_ltr(0, up));
        assert!(!Frame::new(612.0, 792.0, 90).is_horizontal_ltr(0, RIGHT));
        assert!(Frame::new(612.0, 792.0, 90).is_horizontal_ltr(0, up));
        assert!(Frame::new(612.0, 792.0, 180).is_horizontal_ltr(0, left));
        assert!(Frame::new(612.0, 792.0, 270).is_horizontal_ltr(0, down));
        assert!(!Frame::new(612.0, 792.0, 0).is_horizontal_ltr(1, RIGHT));
    }

    #[test]
    fn rotated_rect_stays_on_the_displayed_page() {
        let f = Frame::new(612.0, 792.0, 90);
        assert_eq!(f.page_rect(), Rect::new(0.0, 0.0, 792.0, 612.0));
        let r = f.rect(&Rect::new(10.0, 20.0, 30.0, 40.0));
        assert_eq!(r, Rect::new(752.0, 10.0, 772.0, 30.0));
    }
}
