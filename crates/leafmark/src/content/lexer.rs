//! The content-stream lexer (ISO 32000-1 §7.2, §8.9.7 inline images).

use alloc::vec::Vec;

use super::number::parse_number;

/// One operand. Strings, names and dictionaries borrow the stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Operand<'a> {
    /// A number (integers are converted).
    Num(f32),
    /// A name without the slash, escapes unresolved.
    Name(&'a [u8]),
    /// A literal string's inner bytes, escapes unresolved (see [`super::decode_literal`]).
    Str(&'a [u8]),
    /// A hex string's inner bytes (see [`super::decode_hex`]).
    Hex(&'a [u8]),
    /// `[`.
    ArrBegin,
    /// `]`.
    ArrEnd,
    /// A whole dictionary `<< … >>` (or an inline image's parameters before `ID`).
    Dict(&'a [u8]),
    /// `true` / `false`.
    Bool(bool),
    /// `null`.
    Null,
}

/// Operands beyond this count are dropped (malformed streams).
const MAX_OPERANDS: usize = 8192;

#[inline]
fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\n' | b'\r' | b'\t' | b'\x0c' | b'\0')
}

#[inline]
fn is_delim(b: u8) -> bool {
    matches!(
        b,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

/// A content-stream lexer.
pub struct Lexer<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Lexer<'a> {
    /// A lexer over decoded content bytes.
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn skip_ws(&mut self) {
        let d = self.data;
        while self.pos < d.len() {
            let b = d[self.pos];
            if is_ws(b) {
                self.pos += 1;
            } else if b == b'%' {
                while self.pos < d.len() && d[self.pos] != b'\n' && d[self.pos] != b'\r' {
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
    }

    fn regular(&mut self) -> &'a [u8] {
        let start = self.pos;
        let d = self.data;
        while self.pos < d.len() && !is_ws(d[self.pos]) && !is_delim(d[self.pos]) {
            self.pos += 1;
        }
        &d[start..self.pos]
    }

    /// Reads operands into `ops` (cleared first) up to the next operator and returns it, or
    /// `None` at the end of the stream. `BI … ID … EI` is consumed whole and returned as `BI`
    /// with one `Dict` operand holding the image parameters.
    pub fn next_op(&mut self, ops: &mut Vec<Operand<'a>>) -> Option<&'a [u8]> {
        ops.clear();
        loop {
            self.skip_ws();
            let d = self.data;
            let &b = d.get(self.pos)?;
            let op = match b {
                b'/' => {
                    self.pos += 1;
                    Operand::Name(self.regular())
                }
                b'(' => Operand::Str(self.literal()),
                b'<' if d.get(self.pos + 1) == Some(&b'<') => Operand::Dict(self.dict()),
                b'<' => Operand::Hex(self.hex()),
                b'[' => {
                    self.pos += 1;
                    Operand::ArrBegin
                }
                b']' => {
                    self.pos += 1;
                    Operand::ArrEnd
                }
                b'0'..=b'9' | b'+' | b'-' | b'.' => {
                    let tok = self.regular();
                    match parse_number(tok) {
                        Some(n) => Operand::Num(n),
                        None if tok.is_empty() => {
                            self.pos += 1;
                            continue;
                        }
                        None => Operand::Num(0.0),
                    }
                }
                b')' | b'>' | b'{' | b'}' => {
                    self.pos += 1;
                    continue;
                }
                _ => {
                    let tok = self.regular();
                    match tok {
                        b"true" => Operand::Bool(true),
                        b"false" => Operand::Bool(false),
                        b"null" => Operand::Null,
                        b"BI" => {
                            let params = self.inline_image();
                            ops.clear();
                            ops.push(Operand::Dict(params));
                            return Some(b"BI");
                        }
                        _ => return Some(tok),
                    }
                }
            };
            if ops.len() < MAX_OPERANDS {
                ops.push(op);
            }
        }
    }

    fn literal(&mut self) -> &'a [u8] {
        let d = self.data;
        self.pos += 1;
        let start = self.pos;
        let mut depth = 1usize;
        while self.pos < d.len() {
            match d[self.pos] {
                b'\\' => self.pos += 1,
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        let s = &d[start..self.pos];
                        self.pos += 1;
                        return s;
                    }
                }
                _ => {}
            }
            self.pos += 1;
        }
        self.pos = d.len();
        &d[start..]
    }

    fn hex(&mut self) -> &'a [u8] {
        let d = self.data;
        self.pos += 1;
        let start = self.pos;
        while self.pos < d.len() && d[self.pos] != b'>' {
            self.pos += 1;
        }
        let s = &d[start..self.pos];
        self.pos = (self.pos + 1).min(d.len());
        s
    }

    fn dict(&mut self) -> &'a [u8] {
        let d = self.data;
        let start = self.pos;
        let mut depth = 0usize;
        while self.pos < d.len() {
            match d[self.pos] {
                b'(' => {
                    self.literal();
                    continue;
                }
                b'<' if d.get(self.pos + 1) == Some(&b'<') => {
                    depth += 1;
                    self.pos += 2;
                    continue;
                }
                b'>' if d.get(self.pos + 1) == Some(&b'>') => {
                    self.pos += 2;
                    depth -= 1;
                    if depth == 0 {
                        return &d[start..self.pos];
                    }
                    continue;
                }
                _ => {}
            }
            self.pos += 1;
        }
        &d[start..]
    }

    /// After `BI`: returns the parameter bytes and skips the data through `EI`.
    fn inline_image(&mut self) -> &'a [u8] {
        let d = self.data;
        let start = self.pos;
        let mut params_end = d.len();
        while self.pos + 1 < d.len() {
            if d[self.pos] == b'(' {
                self.literal();
                continue;
            }
            if &d[self.pos..self.pos + 2] == b"ID"
                && (self.pos == 0 || is_ws(d[self.pos - 1]) || is_delim(d[self.pos - 1]))
                && d.get(self.pos + 2).is_none_or(|&c| is_ws(c))
            {
                params_end = self.pos;
                self.pos += 3;
                break;
            }
            self.pos += 1;
        }
        let params = &d[start..params_end.min(d.len())];
        while self.pos + 1 < d.len() {
            if &d[self.pos..self.pos + 2] == b"EI"
                && is_ws(d[self.pos - 1])
                && d.get(self.pos + 2).is_none_or(|&c| is_ws(c) || is_delim(c))
            {
                self.pos += 2;
                return params;
            }
            self.pos += 1;
        }
        self.pos = d.len();
        params
    }
}
