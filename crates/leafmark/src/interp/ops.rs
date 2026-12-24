//! Operator dispatch. Unknown operators are skipped without allocating.

use alloc::vec::Vec;

use hayro_syntax::object::{Name, Number, Object};
use hayro_syntax::page::Resources;

use super::state::{device_space, to_rgb, ColorSpace};
use super::Interp;
use crate::content::{Lexer, Operand};
use crate::geom::Matrix;

fn nums<const N: usize>(ops: &[Operand<'_>]) -> Option<[f32; N]> {
    if ops.len() < N {
        return None;
    }
    let mut out = [0.0; N];
    for (o, v) in ops[ops.len() - N..].iter().zip(out.iter_mut()) {
        match o {
            Operand::Num(n) => *v = *n,
            _ => return None,
        }
    }
    Some(out)
}

fn num_list(ops: &[Operand<'_>], out: &mut [f32; 4]) -> usize {
    let mut n = 0;
    for o in ops {
        if let Operand::Num(v) = o {
            if n < 4 {
                out[n] = *v;
            }
            n += 1;
        }
    }
    n.min(4)
}

fn matrix(m: [f32; 6]) -> Matrix {
    Matrix { m }
}

fn space_of(res: &Resources<'_>, name: &[u8]) -> ColorSpace {
    if let Some(cs) = device_space(name) {
        return cs;
    }
    let obj = res.get_color_space(&Name::new_unescaped(name));
    let family = match &obj {
        Some(Object::Array(a)) => a.iter::<Object<'_>>().next(),
        Some(o) => Some(o.clone()),
        None => None,
    };
    match family {
        Some(Object::Name(n)) if n.as_str() == "ICCBased" => {
            let n = match &obj {
                Some(Object::Array(a)) => a
                    .iter::<hayro_syntax::object::Stream<'_>>()
                    .next()
                    .and_then(|s| s.dict().get::<Number>(b"N"))
                    .map_or(3, |n| n.as_i64()),
                _ => 3,
            };
            match n {
                1 => ColorSpace::Gray,
                4 => ColorSpace::Cmyk,
                _ => ColorSpace::Rgb,
            }
        }
        Some(Object::Name(n)) => device_space(n.as_str().as_bytes()).unwrap_or(ColorSpace::Other),
        _ => ColorSpace::Other,
    }
}

pub(super) fn run<'a>(it: &mut Interp<'_>, content: &[u8], res: &Resources<'a>) {
    let mut lx = Lexer::new(content);
    let mut ops: Vec<Operand<'_>> = Vec::with_capacity(16);
    while let Some(op) = lx.next_op(&mut ops) {
        match op {
            b"BT" => {
                it.tm = Matrix::IDENTITY;
                it.tlm = Matrix::IDENTITY;
            }
            b"ET" => {}
            b"Tf" => {
                if let [.., Operand::Name(n), Operand::Num(s)] = ops.as_slice() {
                    it.set_font(res, n, *s);
                }
            }
            b"Tj" | b"'" | b"\"" | b"TJ" => it.show(op, &ops),
            b"Td" | b"TD" | b"Tm" | b"T*" | b"Tc" | b"Tw" | b"Tz" | b"TL" | b"Ts" | b"Tr" => {
                it.text_state_op(op, &ops)
            }
            b"cm" => {
                if let Some(m) = nums::<6>(&ops) {
                    it.gs.ctm = matrix(m).then(&it.gs.ctm);
                }
            }
            b"q" => it.push(),
            b"Q" => it.pop(),
            b"Do" => {
                if let Some(Operand::Name(n)) = ops.last() {
                    it.do_xobject(res, n);
                }
            }
            b"BI" => it.inline_image(&ops),
            b"BDC" | b"BMC" => it.begin_marked(res, &ops),
            b"EMC" => it.end_marked(),
            b"gs" => {
                if let Some(Operand::Name(n)) = ops.last() {
                    if let Some(d) = res.get_ext_g_state(&Name::new_unescaped(n)) {
                        if let Some(a) = d.get::<f32>(b"ca") {
                            it.gs.fill_alpha = a;
                        }
                        if let Some(a) = d.get::<f32>(b"CA") {
                            it.gs.stroke_alpha = a;
                        }
                        if let Some(w) = d.get::<f32>(b"LW") {
                            it.gs.line_width = w;
                        }
                    }
                }
            }
            b"g" | b"rg" | b"k" | b"G" | b"RG" | b"K" | b"sc" | b"scn" | b"SC" | b"SCN" => {
                let mut c = [0.0f32; 4];
                let n = num_list(&ops, &mut c);
                let stroke = op[0].is_ascii_uppercase();
                let cs = match op {
                    b"g" | b"G" => ColorSpace::Gray,
                    b"rg" | b"RG" => ColorSpace::Rgb,
                    b"k" | b"K" => ColorSpace::Cmyk,
                    _ if stroke => it.gs.stroke_cs,
                    _ => it.gs.fill_cs,
                };
                let rgb = to_rgb(cs, &c[..n]);
                if stroke {
                    it.gs.stroke_cs = cs;
                    it.gs.stroke = rgb;
                } else {
                    it.gs.fill_cs = cs;
                    it.gs.fill = rgb;
                }
            }
            b"cs" | b"CS" => {
                if let Some(Operand::Name(n)) = ops.last() {
                    let cs = space_of(res, n);
                    if op == b"CS" {
                        it.gs.stroke_cs = cs;
                        it.gs.stroke = 0;
                    } else {
                        it.gs.fill_cs = cs;
                        it.gs.fill = 0;
                    }
                }
            }
            b"w" => {
                if let Some([w]) = nums::<1>(&ops) {
                    it.gs.line_width = w;
                }
            }
            b"m" | b"l" | b"c" | b"v" | b"y" | b"h" | b"re" => it.path_op(op, &ops),
            b"S" | b"s" | b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*" | b"n" => it.paint(op),
            b"W" | b"W*" => it.path.clip_pending = true,
            _ => {}
        }
    }
}
