//! JSON writers for the `get_text` outputs, with PyMuPDF's key order: `dict`, `rawdict`,
//! `words` and `blocks`. Bindings that hand JSON across (wasm, CLI) reuse these; bindings that
//! build native objects walk [`TextPage`] directly.

use alloc::string::String;
use core::fmt::Write;

use super::model::{BlockKind, Line, Span, TextPage};
use super::{BlockTuple, WordTuple};
use crate::geom::{Point, Rect};

/// Appends `s` as a JSON string literal.
pub fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Appends a number: the shortest digits that read back as the same `f32`; non-finite as 0.
pub fn write_f32(v: f32, out: &mut String) {
    if v.is_finite() {
        let _ = write!(out, "{v}");
    } else {
        out.push('0');
    }
}

fn write_u(v: impl core::fmt::Display, out: &mut String) {
    let _ = write!(out, "{v}");
}

fn rect(r: &Rect, out: &mut String) {
    out.push('[');
    for (i, v) in [r.x0, r.y0, r.x1, r.y1].into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_f32(v, out);
    }
    out.push(']');
}

fn point(p: Point, out: &mut String) {
    out.push('[');
    write_f32(p.x, out);
    out.push(',');
    write_f32(p.y, out);
    out.push(']');
}

/// `[x0, y0, x1, y1, "text", a, b, c]` rows, one per line of output.
fn rows<'a>(it: impl Iterator<Item = (&'a Rect, &'a str, [u32; 3])>, n: usize, out: &mut String) {
    out.push('[');
    for (i, (bbox, text, tail)) in it.enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        out.push('[');
        for v in [bbox.x0, bbox.y0, bbox.x1, bbox.y1] {
            write_f32(v, out);
            out.push(',');
        }
        write_str(text, out);
        for v in &tail[..n] {
            out.push(',');
            write_u(v, out);
        }
        out.push(']');
    }
    out.push(']');
}

/// `get_text("words")` as a JSON array.
pub fn write_words(ws: &[WordTuple], out: &mut String) {
    let it = ws
        .iter()
        .map(|w| (&w.bbox, w.text.as_str(), [w.block, w.line, w.word]));
    rows(it, 3, out);
}

/// `get_text("blocks")` as a JSON array.
pub fn write_blocks(bs: &[BlockTuple], out: &mut String) {
    let it = bs
        .iter()
        .map(|b| (&b.bbox, b.text.as_str(), [b.number, b.kind as u32, 0]));
    rows(it, 2, out);
}

fn span(p: &TextPage, s: &Span, raw: bool, out: &mut String) {
    out.push_str("{\"size\":");
    write_f32(s.size, out);
    let _ = write!(
        out,
        ",\"flags\":{},\"bidi\":{},\"char_flags\":{},\"font\":",
        s.flags, s.bidi, s.char_flags
    );
    write_str(&s.font, out);
    let _ = write!(
        out,
        ",\"color\":{},\"alpha\":{},\"ascender\":",
        s.color, s.alpha
    );
    write_f32(s.ascender, out);
    out.push_str(",\"descender\":");
    write_f32(s.descender, out);
    let chars = &p.chars[s.chars.start as usize..s.chars.end as usize];
    if !raw {
        out.push_str(",\"text\":");
        let t: String = chars.iter().map(|c| c.c).collect();
        write_str(&t, out);
    }
    out.push_str(",\"origin\":");
    point(s.origin, out);
    out.push_str(",\"bbox\":");
    rect(&s.bbox, out);
    if raw {
        out.push_str(",\"chars\":[");
        for (i, c) in chars.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"origin\":");
            point(c.origin, out);
            out.push_str(",\"bbox\":");
            rect(&c.bbox, out);
            let mut b = [0u8; 4];
            out.push_str(",\"c\":");
            write_str(c.c.encode_utf8(&mut b), out);
            out.push_str(if c.synthetic {
                ",\"synthetic\":true}"
            } else {
                ",\"synthetic\":false}"
            });
        }
        out.push(']');
    }
    out.push('}');
}

fn line(p: &TextPage, l: &Line, spans: &[Span], raw: bool, out: &mut String) {
    out.push_str("{\"spans\":[");
    for (i, s) in spans.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        span(p, s, raw, out);
    }
    let _ = write!(out, "],\"wmode\":{},\"dir\":", l.wmode);
    point(l.dir, out);
    out.push_str(",\"bbox\":");
    rect(&l.bbox, out);
    out.push('}');
}

/// `get_text("dict")` (`raw = false`) or `get_text("rawdict")` (`raw = true`) as JSON.
pub fn write_dict(p: &TextPage, raw: bool, out: &mut String) {
    out.push_str("{\"width\":");
    write_f32(p.width, out);
    out.push_str(",\"height\":");
    write_f32(p.height, out);
    out.push_str(",\"blocks\":[");
    for (bi, b) in p.blocks.iter().enumerate() {
        if bi > 0 {
            out.push_str(",\n");
        }
        let BlockKind::Text(lr) = &b.kind else {
            let _ = write!(out, "{{\"type\":1,\"number\":{},\"bbox\":", b.number);
            rect(&b.bbox, out);
            out.push('}');
            continue;
        };
        let _ = write!(
            out,
            "{{\"type\":0,\"number\":{},\"flags\":0,\"bbox\":",
            b.number
        );
        rect(&p.dict_block_bbox(b), out);
        out.push_str(",\"lines\":[");
        let lines = p.lines[lr.start as usize..lr.end as usize].iter();
        for (li, (l, spans)) in lines
            .filter_map(|l| p.dict_spans(l).map(|s| (l, s)))
            .enumerate()
        {
            if li > 0 {
                out.push(',');
            }
            line(p, l, spans, raw, out);
        }
        out.push_str("]}");
    }
    out.push_str("]}");
}
