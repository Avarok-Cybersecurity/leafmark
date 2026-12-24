//! Rules calibrated from black-box probes and the corpus (see docs/design/11-markdown.md).
mod page_builder;

use leafmark::markdown::{Options, PageInput};
use leafmark::stext::model::TextPage;
use page_builder::*;

fn one_line(spans: &[S]) -> String {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.line(72.0, 100.0, spans);
    md(b.finish())
}

#[test]
fn superscript_sits_outside_italic() {
    let out = one_line(&[
        s("Ashish Vaswani", 11.0).bold(),
        s("\u{2217}", 7.0).sup().italic(),
    ]);
    assert_eq!(out, "**Ashish Vaswani** <sup>_\u{2217}_</sup>\n\n\n");
}

#[test]
fn no_style_space_before_an_unstyled_comma_but_before_a_styled_one() {
    assert_eq!(
        one_line(&[s("states", 11.0), s(" ht", 11.0).italic(), s(", as", 11.0)]),
        "states _ht_, as\n\n\n"
    );
    assert_eq!(
        one_line(&[
            s("( ", 11.0),
            s("x", 11.0).italic(),
            s("1", 11.0),
            s(", ..., xn", 11.0).italic()
        ]),
        "( _x_ 1 _, ..., xn_\n\n\n"
    );
    assert_eq!(
        one_line(&[s("position", 11.0), s(" t", 11.0).italic(), s(".", 11.0)]),
        "position _t_ .\n\n\n"
    );
}

#[test]
fn a_line_starting_with_a_bracket_opens_a_paragraph() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "the Extended Neural GPU", 11.0)
        .text(72.0, 114.0, "[16], ByteNet [18]", 11.0)
        .text(72.0, 128.0, "(paren start", 11.0);
    assert_eq!(
        md(b.finish()),
        "the Extended Neural GPU\n\n[16], ByteNet [18]\n(paren start\n\n\n"
    );
}

#[test]
fn header_lines_of_one_level_join_across_blocks() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.line(100.0, 80.0, &[s("BERT: Pre-training for", 14.0).bold()]);
    b.block()
        .line(150.0, 96.0, &[s("Language Understanding", 14.0).bold()]);
    b.block().text(
        72.0,
        140.0,
        "body text at eleven points makes the body size",
        11.0,
    );
    let out = md(b.finish());
    assert!(
        out.starts_with("# **BERT: Pre-training for** **Language Understanding**\n\n"),
        "{out:?}"
    );
}

fn column_boxes(page: TextPage) -> Vec<leafmark::geom::Rect> {
    let input = PageInput {
        number: 0,
        rotation: 0,
        text: &page,
        drawings: &[],
        links: &[],
        images: &[],
    };
    let o = Options::default().resolve().expect("options");
    leafmark::markdown::page_column_boxes(&input, &o)
}

/// Measured (sp800-53's running header ends in a wide run of spaces): blank spans widen the
/// column finder's block box, while a block of only blank characters (a NUL glyph,
/// bahdanau p2) is no box at all.
#[test]
fn blank_spans_widen_a_block_box_and_a_blank_block_is_none() {
    let page = |tail: &str, nul: bool| {
        let mut b = PageBuilder::new(612.0, 792.0);
        b.line(72.0, 80.0, &[s("Head", 11.0), s(tail, 11.0)]);
        if nul {
            b.block().text(300.0, 200.0, "\u{0}", 11.0);
        }
        b.finish()
    };
    let with_tail = column_boxes(page("          ", true));
    assert_eq!(with_tail.len(), 1, "{with_tail:?}");
    // Negative control: without the blank tail the box ends at the word.
    let without = column_boxes(page("", false));
    assert!(
        with_tail[0].x1 > without[0].x1 + 20.0,
        "{with_tail:?} {without:?}"
    );
}
