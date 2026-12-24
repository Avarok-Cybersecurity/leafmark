//! Text-showing operators (ISO 32000-1 §9.4): glyph positioning and character emission.

use crate::content::{decode_hex, decode_literal, Operand};
use crate::geom::{Matrix, Point};
use crate::options::flags as F;
use crate::stext::model::char_flags as CF;

use super::Interp;

fn translate(x: f32, y: f32) -> Matrix {
    Matrix {
        m: [1.0, 0.0, 0.0, 1.0, x, y],
    }
}

impl Interp<'_> {
    pub(super) fn text_state_op(&mut self, op: &[u8], ops: &[Operand<'_>]) {
        let n = |i: usize| match ops.get(i) {
            Some(Operand::Num(v)) => *v,
            _ => 0.0,
        };
        let t = &mut self.gs.text;
        match op {
            b"Td" => self.td(n(0), n(1)),
            b"TD" => {
                t.tl = -n(1);
                self.td(n(0), n(1));
            }
            b"T*" => {
                let tl = t.tl;
                self.td(0.0, -tl);
            }
            b"Tm" if ops.len() >= 6 => {
                let m = Matrix {
                    m: [n(0), n(1), n(2), n(3), n(4), n(5)],
                };
                self.tm = m;
                self.tlm = m;
            }
            b"Tc" => t.tc = n(0),
            b"Tw" => t.tw = n(0),
            b"Tz" => t.th = n(0) / 100.0,
            b"TL" => t.tl = n(0),
            b"Ts" => t.rise = n(0),
            b"Tr" => t.render = n(0).clamp(0.0, 7.0) as u8,
            _ => {}
        }
    }

    fn td(&mut self, x: f32, y: f32) {
        self.tlm = translate(x, y).then(&self.tlm);
        self.tm = self.tlm;
    }

    pub(super) fn show(&mut self, op: &[u8], ops: &[Operand<'_>]) {
        match op {
            b"'" => {
                let tl = self.gs.text.tl;
                self.td(0.0, -tl);
            }
            b"\"" => {
                if let [Operand::Num(aw), Operand::Num(ac), ..] = ops {
                    self.gs.text.tw = *aw;
                    self.gs.text.tc = *ac;
                }
                let tl = self.gs.text.tl;
                self.td(0.0, -tl);
            }
            _ => {}
        }
        let mut buf = core::mem::take(&mut self.buf);
        let vertical = self
            .gs
            .text
            .font
            .is_some_and(|i| self.out.fonts[i as usize].wmode == 1);
        for o in ops {
            match o {
                Operand::Str(s) | Operand::Hex(s) => {
                    buf.clear();
                    if matches!(o, Operand::Str(_)) {
                        decode_literal(s, &mut buf);
                    } else {
                        decode_hex(s, &mut buf);
                    }
                    self.show_bytes(&buf);
                }
                Operand::Num(adj) if op == b"TJ" => {
                    let t = &self.gs.text;
                    let d = -adj / 1000.0 * t.size;
                    self.tm = if vertical {
                        translate(0.0, d)
                    } else {
                        translate(d * t.th, 0.0)
                    }
                    .then(&self.tm);
                }
                _ => {}
            }
        }
        self.buf = buf;
    }

    fn show_bytes(&mut self, bytes: &[u8]) {
        let Some(fidx) = self.gs.text.font else {
            self.warn("text shown without a font");
            return;
        };
        // Borrowed out of the page's list for the call: cloning the Arc would bounce its shared
        // reference count between threads extracting other pages.
        let fonts = core::mem::take(&mut self.out.fonts);
        self.show_with(&fonts[fidx as usize], fidx, bytes);
        self.out.fonts = fonts;
    }

    fn show_with(&mut self, font: &crate::font::Font, fidx: u16, bytes: &[u8]) {
        let t = self.gs.text.clone();
        let glyph_space = Matrix {
            m: [t.size * t.th, 0.0, 0.0, t.size, 0.0, t.rise],
        };
        // One em along and across the baseline, in page space (the rendering matrix's linear
        // part, which advancing the text matrix leaves unchanged).
        let [a, b, c, d, _, _] = glyph_space.then(&self.tm.then(&self.gs.ctm)).m;
        let ux = Point { x: a, y: b };
        let uy = Point { x: c, y: d };
        let size = libm::sqrtf((ux.x * uy.y - ux.y * uy.x).abs());
        let ulen = libm::sqrtf(ux.x * ux.x + ux.y * ux.y);
        let dir = if ulen > 0.0 {
            Point {
                x: ux.x / ulen,
                y: ux.y / ulen,
            }
        } else {
            Point { x: 1.0, y: 0.0 }
        };
        let (color, alpha, mut cflags) = self.paint_style(t.render);
        if font.flags & crate::stext::model::font_flags::BOLD != 0 {
            cflags |= CF::BOLD as u16;
        }
        let emit = t.render != 7;
        let vertical = font.wmode == 1;
        // Boxes span at least one em: shorter ascender-descender ranges are stretched.
        let (asc, desc) = {
            let h = font.ascender - font.descender;
            if h < 1.0 && h > 0.0 {
                (font.ascender / h, font.descender / h)
            } else if h <= 0.0 {
                (1.0, 0.0)
            } else {
                (font.ascender, font.descender)
            }
        };
        // The text matrix advances glyph by glyph and each origin is read off the glyph's own
        // rendering matrix, in f32 as the reference does: positions then agree bit for bit,
        // which decides gaps that land exactly on a threshold (a `TJ -800` is 0.8 em).
        let ctm = self.gs.ctm;
        let mut tm = self.tm;
        font.decode(bytes, |g| {
            if emit {
                let trm = glyph_space.then(&tm.then(&ctm));
                let o = Point {
                    x: trm.m[4],
                    y: trm.m[5],
                };
                let span = (g.width, asc, desc);
                self.emit_glyph(
                    font,
                    g.uni,
                    g.fallback,
                    o,
                    ux,
                    uy,
                    dir,
                    size,
                    span,
                    (fidx, color, alpha, cflags),
                );
            }
            let ws = if g.word_space { t.tw } else { 0.0 };
            tm = if vertical {
                translate(0.0, -(t.size + t.tc + ws))
            } else {
                translate((g.width * t.size + t.tc + ws) * t.th, 0.0)
            }
            .then(&tm);
        });
        self.tm = tm;
    }

    fn paint_style(&self, render: u8) -> (u32, u8, u16) {
        let styles = self.opts.has(F::TEXT_COLLECT_STYLES);
        let (stroke, flags) = match render {
            0 | 4 => (false, CF::FILLED),
            1 | 5 => (true, CF::STROKED),
            2 | 6 => (
                false,
                if styles {
                    CF::FILLED | CF::STROKED
                } else {
                    CF::FILLED
                },
            ),
            _ => (false, 0),
        };
        let (color, a) = if stroke {
            (self.gs.stroke, self.gs.stroke_alpha)
        } else {
            (self.gs.fill, self.gs.fill_alpha)
        };
        let alpha = if render == 3 {
            0
        } else {
            (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
        };
        (color, alpha, flags as u16)
    }
}
