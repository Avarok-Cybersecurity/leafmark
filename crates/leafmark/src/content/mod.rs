//! Content streams: a zero-copy lexer (operands are borrowed slices, numbers parsed in place)
//! and string decoding helpers.

mod lexer;
mod number;
mod strings;

pub use lexer::{Lexer, Operand};
pub use number::parse_number;
pub use strings::{decode_hex, decode_literal};
