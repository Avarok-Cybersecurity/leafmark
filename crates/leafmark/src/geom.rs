//! Points, rectangles and matrices in PyMuPDF's page space: points, origin at the top-left of
//! the CropBox, y increasing downwards, unrotated page.

/// A point.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    /// Horizontal coordinate.
    pub x: f32,
    /// Vertical coordinate (downwards).
    pub y: f32,
}

/// An axis-aligned rectangle; empty when `x1 <= x0` or `y1 <= y0`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// Left.
    pub x0: f32,
    /// Top.
    pub y0: f32,
    /// Right.
    pub x1: f32,
    /// Bottom.
    pub y1: f32,
}

impl Rect {
    /// The reference's empty rectangle: what `dict` reports for a block with no reported lines.
    pub const EMPTY: Rect = Rect::new(2147483520.0, 2147483520.0, -2147483648.0, -2147483648.0);

    /// A rectangle from its four edges.
    pub const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    /// Width (may be negative for an empty rectangle).
    pub fn width(&self) -> f32 {
        self.x1 - self.x0
    }

    /// Height (may be negative for an empty rectangle).
    pub fn height(&self) -> f32 {
        self.y1 - self.y0
    }

    /// True when the rectangle has no area.
    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    /// The smallest rectangle containing both.
    pub fn union(&self, o: &Rect) -> Rect {
        Rect::new(
            self.x0.min(o.x0),
            self.y0.min(o.y0),
            self.x1.max(o.x1),
            self.y1.max(o.y1),
        )
    }

    /// Like [`Rect::union`], but a point (zero width and zero height) adds nothing, nor grows
    /// from nothing. Text boxes accumulate this way: a zero-width mark still adds its height
    /// (measured).
    pub fn include(&self, o: &Rect) -> Rect {
        let point = |r: &Rect| r.x1 <= r.x0 && r.y1 <= r.y0;
        match (point(self), point(o)) {
            (_, true) => *self,
            (true, false) => *o,
            (false, false) => self.union(o),
        }
    }

    /// The overlap of both (possibly empty).
    pub fn intersect(&self, o: &Rect) -> Rect {
        Rect::new(
            self.x0.max(o.x0),
            self.y0.max(o.y0),
            self.x1.min(o.x1),
            self.y1.min(o.y1),
        )
    }
}

/// A 2-D affine matrix `[a b c d e f]` as in PDF (§8.3.3): `x' = a·x + c·y + e`, `y' = b·x + d·y + f`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    /// Coefficients a, b, c, d, e, f.
    pub m: [f32; 6],
}

impl Matrix {
    /// The identity.
    pub const IDENTITY: Matrix = Matrix {
        m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    };

    /// `self` then `next` (PDF's `self × next`).
    pub fn then(&self, next: &Matrix) -> Matrix {
        let [a, b, c, d, e, f] = self.m;
        let [a2, b2, c2, d2, e2, f2] = next.m;
        Matrix {
            m: [
                a * a2 + b * c2,
                a * b2 + b * d2,
                c * a2 + d * c2,
                c * b2 + d * d2,
                e * a2 + f * c2 + e2,
                e * b2 + f * d2 + f2,
            ],
        }
    }

    /// Transform a point.
    pub fn apply(&self, x: f32, y: f32) -> Point {
        let [a, b, c, d, e, f] = self.m;
        Point {
            x: a * x + c * y + e,
            y: b * x + d * y + f,
        }
    }
}
