//! The page writer: output, scratch buffers and the state the blank-line rules read.

use alloc::string::String;
use alloc::vec::Vec;

use super::blank_lines as bl;
use super::lines::Piece;

/// What was emitted last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Last {
    Nothing,
    Header,
    Body,
    Code,
    Fence,
    Table,
}

pub(super) struct Writer<'o> {
    pub(super) out: &'o mut String,
    pub(super) scratch: String,
    pub(super) raw: String,
    pub(super) tmp: String,
    pub(super) pieces: Vec<Piece>,
    pub(super) in_code: bool,
    pub(super) last: Last,
    pub(super) level: u8,
    pub(super) prev_block: Option<u32>,
    pub(super) prev_bottom: f32,
    pub(super) body_seen: bool,
    pub(super) indent: usize,
    pub(super) emitted: Vec<u32>,
}

impl Writer<'_> {
    /// Make the output end with at least `n` newlines (nothing on an empty page).
    pub(super) fn pad(&mut self, n: usize) {
        if self.out.is_empty() {
            return;
        }
        let have = self.out.len() - self.out.trim_end_matches('\n').len();
        for _ in have..n {
            self.out.push('\n');
        }
    }

    pub(super) fn close_code(&mut self) {
        if self.in_code {
            self.pad(bl::before_fence_close(self.last == Last::Header));
            self.out.push_str("```\n");
            self.in_code = false;
            self.last = Last::Fence;
        }
    }
}
