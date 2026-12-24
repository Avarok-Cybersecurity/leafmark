//! XObjects (§8.8, §8.10), inline images, and annotation appearance streams (§12.5.5).

use alloc::string::String;

use hayro_syntax::object::{Array, Dict, FromBytes, Name, Object, Stream};
use hayro_syntax::page::Resources;

use super::Interp;
use crate::content::Operand;
use crate::geom::{Matrix, Rect};
use crate::options::flags as F;
use crate::stext::ImageInfo;

fn matrix_of(d: &Dict<'_>) -> Matrix {
    let mut m = Matrix::IDENTITY;
    if let Some(a) = d.get::<Array<'_>>(b"Matrix") {
        for (i, v) in a.iter::<f32>().take(6).enumerate() {
            m.m[i] = v;
        }
    }
    m
}

fn rect_of(d: &Dict<'_>, key: &[u8]) -> Option<Rect> {
    let r = d.get::<hayro_syntax::object::Rect>(key)?;
    Some(Rect::new(
        r.x0 as f32,
        r.y0 as f32,
        r.x1 as f32,
        r.y1 as f32,
    ))
}

fn transform_rect(m: &Matrix, r: &Rect) -> Rect {
    let q = [
        m.apply(r.x0, r.y0),
        m.apply(r.x1, r.y0),
        m.apply(r.x0, r.y1),
        m.apply(r.x1, r.y1),
    ];
    q.iter()
        .skip(1)
        .fold(Rect::new(q[0].x, q[0].y, q[0].x, q[0].y), |b, p| {
            Rect::new(b.x0.min(p.x), b.y0.min(p.y), b.x1.max(p.x), b.y1.max(p.y))
        })
}

fn cs_info(o: Option<Object<'_>>) -> (u8, String) {
    let name = match &o {
        Some(Object::Name(n)) => String::from(n.as_str()),
        Some(Object::Array(a)) => a
            .iter::<Name<'_>>()
            .next()
            .map(|n| String::from(n.as_str()))
            .unwrap_or_default(),
        _ => String::new(),
    };
    let n = match name.as_str() {
        "DeviceGray" | "G" | "CalGray" | "Indexed" | "I" | "Separation" => 1,
        "DeviceCMYK" | "CMYK" => 4,
        "" => 0,
        _ => 3,
    };
    (n, name)
}

impl Interp<'_> {
    pub(super) fn do_xobject<'a>(&mut self, res: &Resources<'a>, name: &[u8]) {
        let Some(s) = res.get_x_object(&Name::new_unescaped(name)) else {
            self.warn(alloc::format!(
                "XObject /{} not found",
                String::from_utf8_lossy(name)
            ));
            return;
        };
        match s.dict().get::<Name<'_>>(b"Subtype").as_deref() {
            Some(b"Form") => self.run_form(&s, res, Matrix::IDENTITY),
            Some(b"Image") => {
                let d = s.dict().clone();
                self.image(&d, s.obj_id().obj_number as u32);
            }
            _ => {}
        }
    }

    /// Runs a form: `extra` is applied after the form matrix (annotation placement).
    fn run_form<'a>(&mut self, s: &Stream<'a>, parent: &Resources<'a>, extra: Matrix) {
        if !self.enter_form(Some(s.obj_id())) {
            return;
        }
        let d = s.dict();
        let res = d
            .get::<Dict<'a>>(b"Resources")
            .map(Resources::new)
            .unwrap_or_else(|| parent.clone());
        self.push();
        self.gs.ctm = matrix_of(d).then(&extra).then(&self.gs.ctm);
        if let Some(b) = rect_of(d, b"BBox") {
            let pb = transform_rect(&self.gs.ctm, &b);
            self.gs.clip = self.gs.clip.intersect(&pb);
        }
        match s.decoded() {
            Ok(data) => self.run(&data, &res),
            Err(_) => self.warn("undecodable form XObject"),
        }
        self.pop();
        self.leave_form();
    }

    fn image(&mut self, d: &Dict<'_>, xref: u32) {
        if !self.opts.has(F::TEXT_PRESERVE_IMAGES) {
            return;
        }
        let ctm = self.gs.ctm;
        let bbox = transform_rect(&ctm, &Rect::new(0.0, 0.0, 1.0, 1.0));
        if !self.visible(&bbox) {
            return;
        }
        let g = |k1: &[u8], k2: &[u8]| d.get::<i64>(k1).or_else(|| d.get::<i64>(k2)).unwrap_or(0);
        let (colorspace, cs_name) = cs_info(
            d.get::<Object<'_>>(b"ColorSpace")
                .or_else(|| d.get::<Object<'_>>(b"CS")),
        );
        let info = ImageInfo {
            bbox,
            width: g(b"Width", b"W").max(0) as u32,
            height: g(b"Height", b"H").max(0) as u32,
            bpc: g(b"BitsPerComponent", b"BPC").clamp(0, 255) as u8,
            colorspace,
            cs_name,
            transform: ctm.m,
            xref,
        };
        self.out.images.push((self.out.chars.len() as u32, info));
    }

    pub(super) fn inline_image(&mut self, ops: &[Operand<'_>]) {
        if let [Operand::Dict(raw)] = ops {
            let mut wrapped = alloc::vec::Vec::with_capacity(raw.len() + 4);
            wrapped.extend_from_slice(b"<<");
            wrapped.extend_from_slice(raw);
            wrapped.extend_from_slice(b">>");
            if let Some(d) = Dict::from_bytes(&wrapped) {
                self.image(&d, 0);
            }
        }
    }
}

/// Runs the normal appearance streams of the page's visible, non-link annotations.
pub fn run_annotations<'a>(
    it: &mut Interp<'_>,
    page: &Dict<'a>,
    res: &Resources<'a>,
    page_m: Matrix,
) {
    let Some(annots) = page.get::<Array<'a>>(b"Annots") else {
        return;
    };
    for a in annots.iter::<Dict<'a>>() {
        let sub = a.get::<Name<'_>>(b"Subtype");
        if matches!(sub.as_deref(), Some(b"Link" | b"Popup")) {
            continue;
        }
        let flags = a.get::<i64>(b"F").unwrap_or(0);
        if flags & 2 != 0 || flags & 32 != 0 {
            continue;
        }
        let Some(ap) = a.get::<Dict<'a>>(b"AP") else {
            continue;
        };
        let normal = match ap.get::<Object<'a>>(b"N") {
            Some(Object::Stream(s)) => Some(s),
            Some(Object::Dict(states)) => a
                .get::<Name<'_>>(b"AS")
                .and_then(|s| states.get::<Stream<'a>>(s)),
            _ => None,
        };
        let (Some(s), Some(rect)) = (normal, rect_of(&a, b"Rect")) else {
            continue;
        };
        let fm = matrix_of(s.dict());
        let bb = rect_of(s.dict(), b"BBox")
            .map(|b| transform_rect(&fm, &b))
            .unwrap_or(rect);
        let (sx, sy) = (
            rect.width() / bb.width().max(1e-6),
            rect.height() / bb.height().max(1e-6),
        );
        let fit = Matrix {
            m: [sx, 0.0, 0.0, sy, rect.x0 - bb.x0 * sx, rect.y0 - bb.y0 * sy],
        };
        it.gs = super::state::GState::new(page_m, it.page_box);
        it.run_form(&s, res, fit);
    }
}
