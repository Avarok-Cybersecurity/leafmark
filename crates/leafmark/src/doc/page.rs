//! Page boxes, rotation and the user-space → page-space transform (spec 03 §5).

use hayro_syntax::page::{Page, Rotation};

use crate::geom::{Matrix, Point, Rect};

/// Geometry of one page in PyMuPDF's conventions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageGeom {
    /// `page.rect`: CropBox size after rotation, origin (0, 0).
    pub rect: Rect,
    /// MediaBox, y down, unrotated.
    pub mediabox: Rect,
    /// CropBox relative to the MediaBox, y down, unrotated.
    pub cropbox: Rect,
    /// 0, 90, 180 or 270.
    pub rotation: u16,
    /// Unrotated CropBox width.
    pub width: f32,
    /// Unrotated CropBox height.
    pub height: f32,
    /// Maps PDF user space to page space (top-left of the CropBox, y down).
    pub to_page: Matrix,
}

fn norm(r: hayro_syntax::object::Rect) -> Rect {
    let (x0, x1) = (r.x0.min(r.x1) as f32, r.x0.max(r.x1) as f32);
    let (y0, y1) = (r.y0.min(r.y1) as f32, r.y0.max(r.y1) as f32);
    Rect::new(x0, y0, x1, y1)
}

impl PageGeom {
    /// From a page.
    pub fn of(page: &Page<'_>) -> Self {
        let mb = norm(page.media_box());
        let mut cb = norm(page.crop_box()).intersect(&mb);
        if cb.is_empty() {
            cb = mb;
        }
        let rotation = match page.rotation() {
            Rotation::None => 0,
            Rotation::Horizontal => 90,
            Rotation::Flipped => 180,
            Rotation::FlippedHorizontal => 270,
        };
        let (w, h) = (cb.width(), cb.height());
        let rect = if rotation % 180 == 90 {
            Rect::new(0.0, 0.0, h, w)
        } else {
            Rect::new(0.0, 0.0, w, h)
        };
        Self {
            rect,
            mediabox: Rect::new(0.0, 0.0, mb.width(), mb.height()),
            cropbox: Rect::new(cb.x0 - mb.x0, mb.y1 - cb.y1, cb.x1 - mb.x0, mb.y1 - cb.y0),
            rotation,
            width: w,
            height: h,
            to_page: Matrix {
                m: [1.0, 0.0, 0.0, -1.0, -cb.x0, cb.y1],
            },
        }
    }

    /// `cropbox_position`.
    pub fn cropbox_position(&self) -> Point {
        Point {
            x: self.cropbox.x0,
            y: self.cropbox.y0,
        }
    }

    /// `rotation_matrix`: unrotated → rotated page space.
    pub fn rotation_matrix(&self) -> Matrix {
        let (w, h) = (self.width, self.height);
        let m = match self.rotation {
            90 => [0.0, 1.0, -1.0, 0.0, h, 0.0],
            180 => [-1.0, 0.0, 0.0, -1.0, w, h],
            270 => [0.0, -1.0, 1.0, 0.0, 0.0, w],
            _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        };
        Matrix { m }
    }
}
