//! Marked content (§14.6) with `/ActualText` replacement (§14.9.4).

use alloc::string::String;
use alloc::vec::Vec;

use hayro_syntax::object::{Dict, FromBytes, Name};
use hayro_syntax::page::Resources;

use super::{Interp, RawChar};
use crate::content::Operand;
use crate::geom::Rect;
use crate::text_string::decode_text_string;

struct Capture {
    text: String,
    first: Option<RawChar>,
    bbox: Rect,
}

/// The marked-content stack; at most the outermost `/ActualText` captures glyphs.
#[derive(Default)]
pub struct Marked {
    stack: Vec<Option<Capture>>,
    active: usize,
}

impl Marked {
    /// Swallows `rc` into the active ActualText, if any.
    pub fn capture(&mut self, rc: &RawChar, ignore: bool) -> bool {
        if ignore || self.active == 0 {
            return false;
        }
        let Some(c) = self.stack.iter_mut().flatten().next() else {
            return false;
        };
        match c.first {
            None => {
                c.first = Some(*rc);
                c.bbox = rc.bbox;
            }
            Some(_) => c.bbox = c.bbox.union(&rc.bbox),
        }
        true
    }
}

fn actual_text(d: &Dict<'_>) -> Option<String> {
    d.get::<hayro_syntax::object::String<'_>>(b"ActualText")
        .map(|s| decode_text_string(s.as_bytes()))
}

impl Interp<'_> {
    pub(super) fn begin_marked<'a>(&mut self, res: &Resources<'a>, ops: &[Operand<'_>]) {
        let props = match ops {
            [.., Operand::Dict(raw)] => Dict::from_bytes(raw),
            [Operand::Name(_), Operand::Name(p)] => {
                res.properties.get::<Dict<'_>>(Name::new_unescaped(p))
            }
            _ => None,
        };
        let ignore = self.opts.has(crate::options::flags::TEXT_IGNORE_ACTUALTEXT);
        let text = props.and_then(|d| {
            actual_text(&d).or_else(|| {
                let mcid = d
                    .get::<i64>(b"MCID")
                    .filter(|_| !self.in_form() && !ignore)?;
                self.mcid_text.get(usize::try_from(mcid).ok()?)?.clone()
            })
        });
        let cap = text.map(|text| Capture {
            text,
            first: None,
            bbox: Rect::default(),
        });
        if cap.is_some() {
            self.marked.active += 1;
        }
        if self.marked.stack.len() < 256 {
            self.marked.stack.push(cap);
        }
    }

    pub(super) fn end_marked(&mut self) {
        let Some(top) = self.marked.stack.pop() else {
            return;
        };
        let Some(cap) = top else { return };
        self.marked.active -= 1;
        let Some(first) = cap.first else { return };
        let n = cap.text.chars().count().max(1) as f32;
        let along = (cap.bbox.x1 - first.origin.x).max(0.0);
        for (k, c) in cap.text.chars().enumerate() {
            let mut rc = first;
            rc.c = c;
            let step = along / n;
            rc.origin.x = first.origin.x + step * k as f32;
            rc.bbox = Rect::new(rc.origin.x, cap.bbox.y0, rc.origin.x + step, cap.bbox.y1);
            rc.adv = step;
            rc.char_flags &= !(crate::stext::model::char_flags::UNICODE_IS_CID as u16);
            if self.marked.capture(&rc, false) || !self.visible(&rc.bbox) {
                continue;
            }
            self.out.chars.push(rc);
        }
    }
}
