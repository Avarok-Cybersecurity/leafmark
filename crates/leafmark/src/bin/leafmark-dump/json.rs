//! Minimal JSON writers for the outputs, mirroring PyMuPDF's key order.

use std::fmt::Write;

use leafmark::stext::{BlockKind, BlockTuple, TextPage, WordTuple};

pub fn esc(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn f(v: f32, out: &mut String) {
    if v.is_finite() {
        write!(out, "{}", v).unwrap();
    } else {
        out.push('0');
    }
}

fn rect(r: &leafmark::geom::Rect, out: &mut String) {
    out.push('[');
    for (i, v) in [r.x0, r.y0, r.x1, r.y1].iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        f(*v, out);
    }
    out.push(']');
}

pub fn words(ws: &[WordTuple], out: &mut String) {
    out.push('[');
    for (i, w) in ws.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        out.push('[');
        for v in [w.bbox.x0, w.bbox.y0, w.bbox.x1, w.bbox.y1] {
            f(v, out);
            out.push(',');
        }
        esc(&w.text, out);
        write!(out, ",{},{},{}]", w.block, w.line, w.word).unwrap();
    }
    out.push(']');
}

pub fn blocks(bs: &[BlockTuple], out: &mut String) {
    out.push('[');
    for (i, b) in bs.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        out.push('[');
        for v in [b.bbox.x0, b.bbox.y0, b.bbox.x1, b.bbox.y1] {
            f(v, out);
            out.push(',');
        }
        esc(&b.text, out);
        write!(out, ",{},{}]", b.number, b.kind).unwrap();
    }
    out.push(']');
}

pub fn dict(p: &TextPage, out: &mut String) {
    out.push_str("{\"width\":");
    f(p.width, out);
    out.push_str(",\"height\":");
    f(p.height, out);
    out.push_str(",\"blocks\":[");
    for (bi, b) in p.blocks.iter().enumerate() {
        if bi > 0 {
            out.push_str(",\n");
        }
        let BlockKind::Text(lr) = &b.kind else {
            write!(out, "{{\"type\":1,\"number\":{},\"bbox\":", b.number).unwrap();
            rect(&b.bbox, out);
            out.push('}');
            continue;
        };
        write!(
            out,
            "{{\"type\":0,\"number\":{},\"flags\":0,\"bbox\":",
            b.number
        )
        .unwrap();
        rect(&b.bbox, out);
        out.push_str(",\"lines\":[");
        for (li, l) in p.lines[lr.start as usize..lr.end as usize]
            .iter()
            .enumerate()
        {
            if li > 0 {
                out.push(',');
            }
            out.push_str("{\"spans\":[");
            for (si, s) in p.spans[l.spans.start as usize..l.spans.end as usize]
                .iter()
                .enumerate()
            {
                if si > 0 {
                    out.push(',');
                }
                out.push_str("{\"size\":");
                f(s.size, out);
                write!(
                    out,
                    ",\"flags\":{},\"bidi\":{},\"char_flags\":{},\"font\":",
                    s.flags, s.bidi, s.char_flags
                )
                .unwrap();
                esc(&s.font, out);
                write!(
                    out,
                    ",\"color\":{},\"alpha\":{},\"ascender\":",
                    s.color, s.alpha
                )
                .unwrap();
                f(s.ascender, out);
                out.push_str(",\"descender\":");
                f(s.descender, out);
                out.push_str(",\"text\":");
                let t: String = p.chars[s.chars.start as usize..s.chars.end as usize]
                    .iter()
                    .map(|c| c.c)
                    .collect();
                esc(&t, out);
                out.push_str(",\"origin\":[");
                f(s.origin.x, out);
                out.push(',');
                f(s.origin.y, out);
                out.push_str("],\"bbox\":");
                rect(&s.bbox, out);
                out.push('}');
            }
            write!(out, "],\"wmode\":{},\"dir\":[", l.wmode).unwrap();
            f(l.dir.x, out);
            out.push(',');
            f(l.dir.y, out);
            out.push_str("],\"bbox\":");
            rect(&l.bbox, out);
            out.push('}');
        }
        out.push_str("]}");
    }
    out.push_str("]}");
}
