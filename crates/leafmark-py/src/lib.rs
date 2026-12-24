//! `leafmark._leafmark`: the Python extension behind the `leafmark` package. A thin layer over
//! the core crate: argument parsing, Python object construction, file I/O, threads and the GIL.
//! Every rule and default lives in the core.

#![forbid(unsafe_code)]

mod docinfo;
mod document;
mod errors;
mod exec;
mod geom;
mod gettext;
mod headers;
mod ident;
mod kwargs;
mod markdown;
mod page;
mod source;
mod textout;

use leafmark::options::flags as F;
use leafmark::stext::model::font_flags;
use pyo3::prelude::*;
use pyo3::types::PyAny;

/// `open(filename=None, stream=None, filetype=None)`; `open("pdf", data)` also works.
#[pyfunction]
#[pyo3(signature = (filename=None, stream=None, filetype=None))]
fn open(
    py: Python<'_>,
    filename: Option<&Bound<'_, PyAny>>,
    stream: Option<&Bound<'_, PyAny>>,
    filetype: Option<&str>,
) -> PyResult<document::Document> {
    document::open_any(py, filename, stream, filetype)
}

/// The worker count `threads=None` uses: every core available to the process.
#[pyfunction]
fn default_threads() -> usize {
    exec::all_cores()
}

fn add_constants(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let flags: [(&str, u32); 30] = [
        ("TEXT_PRESERVE_LIGATURES", F::TEXT_PRESERVE_LIGATURES),
        ("TEXT_PRESERVE_WHITESPACE", F::TEXT_PRESERVE_WHITESPACE),
        ("TEXT_PRESERVE_IMAGES", F::TEXT_PRESERVE_IMAGES),
        ("TEXT_INHIBIT_SPACES", F::TEXT_INHIBIT_SPACES),
        ("TEXT_DEHYPHENATE", F::TEXT_DEHYPHENATE),
        ("TEXT_PRESERVE_SPANS", F::TEXT_PRESERVE_SPANS),
        ("TEXT_CLIP", F::TEXT_CLIP),
        ("TEXT_MEDIABOX_CLIP", F::TEXT_MEDIABOX_CLIP),
        (
            "TEXT_CID_FOR_UNKNOWN_UNICODE",
            F::TEXT_CID_FOR_UNKNOWN_UNICODE,
        ),
        (
            "TEXT_USE_CID_FOR_UNKNOWN_UNICODE",
            F::TEXT_USE_CID_FOR_UNKNOWN_UNICODE,
        ),
        ("TEXT_COLLECT_STRUCTURE", F::TEXT_COLLECT_STRUCTURE),
        ("TEXT_ACCURATE_BBOXES", F::TEXT_ACCURATE_BBOXES),
        ("TEXT_COLLECT_VECTORS", F::TEXT_COLLECT_VECTORS),
        ("TEXT_IGNORE_ACTUALTEXT", F::TEXT_IGNORE_ACTUALTEXT),
        ("TEXT_SEGMENT", F::TEXT_SEGMENT),
        ("TEXT_STEXT_SEGMENT", F::TEXT_STEXT_SEGMENT),
        ("TEXT_PARAGRAPH_BREAK", F::TEXT_PARAGRAPH_BREAK),
        ("TEXT_TABLE_HUNT", F::TEXT_TABLE_HUNT),
        ("TEXT_COLLECT_STYLES", F::TEXT_COLLECT_STYLES),
        (
            "TEXT_USE_GID_FOR_UNKNOWN_UNICODE",
            F::TEXT_USE_GID_FOR_UNKNOWN_UNICODE,
        ),
        ("TEXT_CLIP_RECT", F::TEXT_CLIP_RECT),
        ("TEXT_ACCURATE_ASCENDERS", F::TEXT_ACCURATE_ASCENDERS),
        (
            "TEXT_ACCURATE_SIDE_BEARINGS",
            F::TEXT_ACCURATE_SIDE_BEARINGS,
        ),
        ("TEXT_LAZY_VECTORS", F::TEXT_LAZY_VECTORS),
        ("TEXT_FUZZY_VECTORS", F::TEXT_FUZZY_VECTORS),
        ("TEXT_FONT_SUPERSCRIPT", font_flags::SUPERSCRIPT),
        ("TEXT_FONT_ITALIC", font_flags::ITALIC),
        ("TEXT_FONT_SERIFED", font_flags::SERIF),
        ("TEXT_FONT_MONOSPACED", font_flags::MONOSPACED),
        ("TEXT_FONT_BOLD", font_flags::BOLD),
    ];
    // Defaults per get_text option (spec 03 §6.1): xml shares text's, html/xhtml share dict's.
    let defaults: [(&str, u32); 9] = [
        ("TEXTFLAGS_TEXT", F::TEXTFLAGS_TEXT),
        ("TEXTFLAGS_WORDS", F::TEXTFLAGS_WORDS),
        ("TEXTFLAGS_BLOCKS", F::TEXTFLAGS_BLOCKS),
        ("TEXTFLAGS_XML", F::TEXTFLAGS_TEXT),
        ("TEXTFLAGS_DICT", F::TEXTFLAGS_DICT),
        ("TEXTFLAGS_RAWDICT", F::TEXTFLAGS_RAWDICT),
        ("TEXTFLAGS_HTML", F::TEXTFLAGS_DICT),
        ("TEXTFLAGS_XHTML", F::TEXTFLAGS_DICT),
        ("TEXTFLAGS_SEARCH", F::TEXTFLAGS_SEARCH),
    ];
    // PyMuPDF's non-extraction TEXT_* enumerations (spec 03 §6.1), for code that imports them.
    let other: [(&str, u32); 12] = [
        ("TEXT_ALIGN_LEFT", 0),
        ("TEXT_ALIGN_CENTER", 1),
        ("TEXT_ALIGN_RIGHT", 2),
        ("TEXT_ALIGN_JUSTIFY", 3),
        ("TEXT_ENCODING_LATIN", 0),
        ("TEXT_ENCODING_GREEK", 1),
        ("TEXT_ENCODING_CYRILLIC", 2),
        ("TEXT_OUTPUT_TEXT", 0),
        ("TEXT_OUTPUT_HTML", 1),
        ("TEXT_OUTPUT_JSON", 2),
        ("TEXT_OUTPUT_XML", 3),
        ("TEXT_OUTPUT_XHTML", 4),
    ];
    for (name, value) in flags.iter().chain(&defaults).chain(&other) {
        m.add(*name, *value)?;
    }
    Ok(())
}

#[pymodule]
fn _leafmark(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    errors::register(m)?;
    add_constants(m)?;
    m.add_class::<document::Document>()?;
    m.add_class::<page::Page>()?;
    m.add_class::<geom::Rect>()?;
    m.add_class::<geom::Point>()?;
    m.add_class::<headers::IdentifyHeaders>()?;
    m.add_class::<headers::TocHeaders>()?;
    m.add_function(wrap_pyfunction!(open, m)?)?;
    m.add_function(wrap_pyfunction!(default_threads, m)?)?;
    m.add_function(wrap_pyfunction!(markdown::to_markdown, m)?)?;
    m.add_function(wrap_pyfunction!(markdown::_markdown_defaults, m)?)?;
    m.add_function(wrap_pyfunction!(markdown::_header_defaults, m)?)?;
    Ok(())
}
