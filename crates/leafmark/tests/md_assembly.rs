//! Spec 02 A2 (line breaks, blank lines, whitespace, dehyphenation, characters).
mod page_builder;

use leafmark::markdown::Options;
use page_builder::*;

#[test]
fn a2_1_lines_are_not_reflowed() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "first line", 11.0)
        .text(72.0, 114.0, "second line", 11.0);
    assert_eq!(md(b.finish()), "first line\nsecond line\n\n\n");
}

#[test]
fn a2_2_same_baseline_lines_rejoin_with_one_space() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "far", 11.0)
        .text(272.0, 100.0, "apart", 11.0);
    assert_eq!(md(b.finish()), "far apart\n\n\n");
}

#[test]
fn a2_2_rejoined_lines_go_left_to_right() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(272.0, 100.0, "apart", 11.0)
        .text(72.0, 100.0, "far", 11.0);
    assert_eq!(md(b.finish()), "far apart\n\n\n");
}

#[test]
fn a2_3_new_block_adds_one_blank_line() {
    let mut b = PageBuilder::new(612.0, 792.0);
    // Gap between boxes 3.9 pt < half the line height (7.56 pt): one blank line.
    b.text(72.0, 100.0, "line 3", 11.0)
        .block()
        .text(72.0, 119.0, "line 4", 11.0);
    assert_eq!(md(b.finish()), "line 3\n\nline 4\n\n\n");
}

#[test]
fn a2_4_large_gap_adds_two_blank_lines() {
    let mut b = PageBuilder::new(612.0, 792.0);
    // Gap 7.7 pt > 7.56 pt.
    b.text(72.0, 100.0, "above", 11.0)
        .block()
        .text(72.0, 122.81, "below", 11.0);
    assert_eq!(md(b.finish()), "above\n\n\nbelow\n\n\n");
    let mut b = PageBuilder::new(612.0, 792.0);
    // Gap 7.4 pt < 7.56 pt.
    b.text(72.0, 100.0, "above", 11.0)
        .block()
        .text(72.0, 122.5, "below", 11.0);
    assert_eq!(md(b.finish()), "above\n\nbelow\n\n\n");
}

#[test]
fn a2_5_empty_page_is_empty_and_text_starts_immediately() {
    assert_eq!(md(PageBuilder::new(612.0, 792.0).finish()), "");
}

#[test]
fn a2_6_page_separators_and_concatenation() {
    let mut a = PageBuilder::new(612.0, 792.0);
    a.text(72.0, 100.0, "one", 11.0);
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "two", 11.0);
    let pages = [
        PageData::new(a.finish()),
        PageData::new(PageBuilder::new(612.0, 792.0).finish()),
        PageData::new(b.finish()),
    ];
    assert_eq!(md_with(&pages, &Options::default()), "one\n\n\ntwo\n\n\n");
    let o = Options {
        page_separators: true,
        ..Options::default()
    };
    assert_eq!(
        md_with(&pages, &o),
        "one\n\n\n\n\n--- end of page=0 ---\n\n\n\n--- end of page=1 ---\n\ntwo\n\n\n\n\n--- end of page=2 ---\n\n"
    );
}

#[test]
fn a2_7_whitespace_rules() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "two  spaces", 11.0)
        .text(72.0, 114.0, "three   spaces", 11.0)
        .text(72.0, 128.0, "five     x", 11.0)
        .text(72.0, 142.0, "  leading spaces", 11.0)
        .text(
            72.0,
            156.0,
            "nbsp\u{a0}here and\u{2009}thin zero\u{200b}width",
            11.0,
        );
    assert_eq!(
        md(b.finish()),
        "two spaces\nthree  spaces\nfive   x\nleading spaces\nnbsp here and thin zero\u{200b}width\n\n\n"
    );
}

#[test]
fn a2_8_dehyphenation_joins_without_hyphen_or_space() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "hyphen-", 11.0)
        .text(72.0, 114.0, "ated", 11.0);
    b.text(72.0, 128.0, "lower-", 11.0)
        .text(72.0, 142.0, "Upper next", 11.0);
    b.text(72.0, 156.0, "English-", 11.0)
        .text(72.0, 170.0, "to-German", 11.0);
    assert_eq!(
        md(b.finish()),
        "hyphenated\nlowerUpper next\nEnglishto-German\n\n\n"
    );
}

#[test]
fn a2_8_no_dehyphenation_across_blocks() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "end-", 11.0)
        .block()
        .text(72.0, 118.0, "start", 11.0);
    assert_eq!(md(b.finish()), "end-\n\nstart\n\n\n");
}

#[test]
fn a2_9_ligatures_and_arabic_presentation_forms_expand() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "\u{fb01}nd \u{fb02}ow e\u{fb03}cient", 11.0);
    assert_eq!(md(b.finish()), "find flow efficient\n\n\n");
}

#[test]
fn a2_10_unmapped_characters_become_replacement_unless_use_glyphs() {
    let mk = || {
        let mut b = PageBuilder::new(612.0, 792.0);
        let f = leafmark::stext::model::char_flags::FILLED
            | leafmark::stext::model::char_flags::UNICODE_IS_CID;
        b.line(72.0, 100.0, &[s("ab", 11.0).cflags(f)]);
        PageData::new(b.finish())
    };
    assert_eq!(
        md_with(&[mk()], &Options::default()),
        "\u{fffd}\u{fffd}\n\n\n"
    );
    let o = Options {
        use_glyphs: true,
        ..Options::default()
    };
    assert_eq!(md_with(&[mk()], &o), "ab\n\n\n");
}

#[test]
fn a2_11_no_markdown_escaping() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(
        72.0,
        100.0,
        "Specials * _ ` # < > & | [ ] \u{b2}\u{2122}\u{bd}",
        11.0,
    );
    assert_eq!(
        md(b.finish()),
        "Specials * _ ` # < > & | [ ] \u{b2}\u{2122}\u{bd}\n\n\n"
    );
}
