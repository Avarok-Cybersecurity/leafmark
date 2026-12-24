//! The content interpreter: walks a page's content (and its forms and annotation appearances)
//! and emits positioned characters, image placements and drawings.

mod emit;
mod marked;
mod ops;
mod path;
mod state;
mod text;
mod xobject;

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use hayro_syntax::object::ObjectIdentifier;
use hayro_syntax::page::Resources;

use crate::font::{Font, FontCache};
use crate::geom::{Matrix, Point, Rect};
use crate::options::ExtractOptions;
use crate::stext::ImageInfo;
use crate::vector::Drawing;
use state::GState;

/// One character as emitted by the interpreter, in page space.
#[derive(Debug, Clone, Copy)]
pub struct RawChar {
    /// The scalar.
    pub c: char,
    /// Baseline origin.
    pub origin: Point,
    /// Box (advance × ascender..descender, transformed).
    pub bbox: Rect,
    /// Unit writing direction.
    pub dir: Point,
    /// Advance length along `dir` including spacing (pen movement).
    pub adv: f32,
    /// Effective font size.
    pub size: f32,
    /// Index into [`RawPage::fonts`].
    pub font: u16,
    /// sRGB.
    pub color: u32,
    /// 0..=255.
    pub alpha: u8,
    /// `char_flags` bits known at emission (filled, stroked, CID/GID fallback).
    pub char_flags: u16,
}

/// Everything the interpreter found on a page, in content order.
#[derive(Debug, Default)]
pub struct RawPage {
    /// Characters.
    pub chars: Vec<RawChar>,
    /// Image placements, each with the number of characters emitted before it.
    pub images: Vec<(u32, ImageInfo)>,
    /// Fonts referenced by `RawChar::font`.
    pub fonts: Vec<Arc<Font>>,
    /// Painted paths (when requested).
    pub drawings: Vec<Drawing>,
    /// Skipped malformed input.
    pub warnings: Vec<String>,
}

/// Interpreter state for one page.
pub struct Interp<'d> {
    pub(crate) fonts: &'d FontCache,
    pub(crate) opts: ExtractOptions,
    pub(crate) gs: GState,
    stack: Vec<GState>,
    pub(crate) tm: Matrix,
    pub(crate) tlm: Matrix,
    pub(crate) out: RawPage,
    font_slots: Vec<(usize, Vec<u8>, u16)>,
    pub(crate) path: path::PathState,
    pub(crate) marked: marked::Marked,
    form_stack: Vec<ObjectIdentifier>,
    pub(crate) buf: Vec<u8>,
    /// The page area (CropBox) in page space.
    pub(crate) page_box: Rect,
    /// Structure-element replacement text per MCID of the page content.
    pub(crate) mcid_text: Vec<Option<String>>,
}

/// Forms nested deeper than this are skipped.
const MAX_FORM_DEPTH: usize = 32;

impl<'d> Interp<'d> {
    /// A fresh interpreter; `page_m` maps user space to page space.
    pub fn new(fonts: &'d FontCache, opts: ExtractOptions, page_m: Matrix, page_box: Rect) -> Self {
        Self {
            fonts,
            opts,
            gs: GState::new(page_m, page_box),
            stack: Vec::new(),
            tm: Matrix::IDENTITY,
            tlm: Matrix::IDENTITY,
            out: RawPage::default(),
            font_slots: Vec::new(),
            path: path::PathState::default(),
            marked: marked::Marked::default(),
            form_stack: Vec::new(),
            buf: Vec::new(),
            page_box,
            mcid_text: Vec::new(),
        }
    }

    /// Supplies the structure tree's replacement text for the page's MCIDs.
    pub fn set_mcid_text(&mut self, t: Vec<Option<String>>) {
        self.mcid_text = t;
    }

    /// Whether a form XObject is being run (its MCIDs belong to the form, not the page).
    pub(crate) fn in_form(&self) -> bool {
        !self.form_stack.is_empty()
    }

    /// The result.
    pub fn finish(self) -> RawPage {
        self.out
    }

    pub(crate) fn push(&mut self) {
        if self.stack.len() < 4096 {
            self.stack.push(self.gs.clone());
        }
    }

    pub(crate) fn pop(&mut self) {
        if let Some(g) = self.stack.pop() {
            self.gs = g;
        }
    }

    /// Runs a content stream with its resources.
    pub fn run<'a>(&mut self, content: &[u8], res: &Resources<'a>) {
        let base_depth = self.stack.len();
        ops::run(self, content, res);
        while self.stack.len() > base_depth {
            self.pop();
        }
    }

    pub(crate) fn warn(&mut self, msg: impl Into<String>) {
        if self.out.warnings.len() < 64 {
            self.out.warnings.push(msg.into());
        }
    }

    /// Selects font `name` from `res`, loading it through the document cache.
    pub(crate) fn set_font<'a>(&mut self, res: &Resources<'a>, name: &[u8], size: f32) {
        let key = res.fonts.data().as_ptr() as usize;
        let slot = self
            .font_slots
            .iter()
            .find(|s| s.0 == key && s.1 == name)
            .map(|s| s.2);
        let idx = match slot {
            Some(i) => Some(i),
            None => self
                .load_font(res, name)
                .inspect(|&i| self.font_slots.push((key, name.to_vec(), i))),
        };
        self.gs.text.size = size;
        self.gs.text.font = idx.map(|i| (self.out.fonts[i as usize].clone(), i));
    }

    fn load_font<'a>(&mut self, res: &Resources<'a>, name: &[u8]) -> Option<u16> {
        let n = hayro_syntax::object::Name::new_unescaped(name);
        let Some(dict) = res.get_font(&n) else {
            self.warn(alloc::format!(
                "font /{} not found",
                String::from_utf8_lossy(name)
            ));
            return None;
        };
        let id = dict.obj_id().map(|o| (o.obj_number, o.gen_number));
        let mut warnings = Vec::new();
        let font = match id {
            Some(id) => self.fonts.get_or_insert(id, || {
                crate::font::load_font(&dict, Some(id), &mut warnings)
            }),
            None => Arc::new(crate::font::load_font(&dict, None, &mut warnings)),
        };
        for w in warnings {
            self.warn(w);
        }
        if let Some(i) = self.out.fonts.iter().position(|f| Arc::ptr_eq(f, &font)) {
            return Some(i as u16);
        }
        self.out.fonts.push(font);
        Some((self.out.fonts.len() - 1) as u16)
    }

    pub(crate) fn enter_form(&mut self, id: Option<ObjectIdentifier>) -> bool {
        if self.form_stack.len() >= MAX_FORM_DEPTH {
            self.warn("form XObjects nested too deeply");
            return false;
        }
        if let Some(id) = id {
            if self.form_stack.contains(&id) {
                self.warn("recursive form XObject");
                return false;
            }
            self.form_stack.push(id);
        } else {
            self.form_stack.push(ObjectIdentifier::new(-1, 0));
        }
        true
    }

    pub(crate) fn leave_form(&mut self) {
        self.form_stack.pop();
    }
}

pub use xobject::run_annotations;
