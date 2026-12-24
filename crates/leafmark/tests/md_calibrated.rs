//! Rules calibrated from black-box probes and the corpus (see docs/design/11-markdown.md).
mod page_builder;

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

#[test]
fn left_column_first_even_when_the_right_column_starts_higher() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(
        150.0,
        60.0,
        "A Title Spanning Both Columns Of The Page Here",
        11.0,
    );
    b.block();
    for k in 0..5 {
        b.text(320.0, 100.0 + 14.0 * k as f32, &format!("right {k}"), 11.0);
    }
    b.block().text(72.0, 150.0, "Abstract", 11.0);
    b.block();
    for k in 0..3 {
        b.text(72.0, 170.0 + 14.0 * k as f32, &format!("left {k}"), 11.0);
    }
    let out = md(b.finish());
    let (l, r) = (out.find("left 0").unwrap(), out.find("right 0").unwrap());
    assert!(out.starts_with("A Title"), "{out:?}");
    assert!(out.find("Abstract").unwrap() < r && l < r, "{out:?}");
}
