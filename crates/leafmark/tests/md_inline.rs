//! Spec 02 A3 (inline styling) and A8 (links).
mod page_builder;

use leafmark::geom::Rect;
use leafmark::markdown::Options;
use leafmark::stext::model::char_flags as cf;
use leafmark::vector::Link;
use page_builder::*;

fn one_line(spans: &[S]) -> String {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.line(72.0, 100.0, spans);
    md(b.finish())
}

#[test]
fn a3_1_to_a3_3_bold_italic_bolditalic() {
    assert_eq!(
        one_line(&[s("bold words here", 11.0).bold()]),
        "**bold words here**\n\n\n"
    );
    assert_eq!(
        one_line(&[s("italic words here", 11.0).italic()]),
        "_italic words here_\n\n\n"
    );
    assert_eq!(
        one_line(&[s("bolditalic words here", 11.0).bold().italic()]),
        "**_bolditalic words here_**\n\n\n"
    );
}

#[test]
fn a3_4_mono_inside_a_text_line() {
    let out = one_line(&[
        s("plain ", 11.0),
        s("boldmono", 11.0).mono().bold(),
        s(" plain ", 11.0),
        s("itmono", 11.0).mono().italic(),
        s(" end", 11.0),
    ]);
    assert_eq!(out, "plain **`boldmono`** plain _`itmono`_ end\n\n\n");
}

#[test]
fn a3_5_superscript_and_style_change_spacing() {
    assert_eq!(
        one_line(&[s("x", 11.0), s("2", 7.0).sup(), s("+y", 11.0)]),
        "x <sup>2</sup> +y\n\n\n"
    );
    // A lowered subscript has no superscript flag: no markup.
    assert_eq!(
        one_line(&[s("H", 11.0), s("2", 7.0), s("O", 11.0)]),
        "H2O\n\n\n"
    );
}

#[test]
fn a3_6_a3_7_strike_and_underline_from_char_flags() {
    assert_eq!(
        one_line(&[s("struck text", 11.0).cflags(cf::FILLED | cf::STRIKEOUT)]),
        "~~struck text~~\n\n\n"
    );
    assert_eq!(
        one_line(&[s("under text", 11.0).cflags(cf::FILLED | cf::UNDERLINE)]),
        "<u>under text</u>\n\n\n"
    );
    assert_eq!(
        one_line(&[s("bs", 11.0).bold().cflags(cf::FILLED | cf::STRIKEOUT)]),
        "**~~bs~~**\n\n\n"
    );
}

#[test]
fn a3_6_a3_7_strike_and_underline_from_vector_rules() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "struck", 11.0)
        .block()
        .line(72.0, 200.0, &[s("Name", 11.0).bold()]);
    let mut p = PageData::new(b.finish());
    // Through the middle of "struck" (baseline 100, x-height ≈ 5.5) and just under "Name".
    p.drawings = vec![
        stroke_line(70.0, 96.5, 110.0, 96.5),
        stroke_line(70.0, 201.0, 100.0, 201.0),
    ];
    let o = Options {
        table_strategy: leafmark::markdown::TableStrategy::Disabled,
        ..Options::default()
    };
    assert_eq!(md_with(&[p], &o), "~~struck~~\n\n\n**<u>Name</u>**\n\n\n");
}

#[test]
fn a3_8_fake_bold_duplicate_is_printed_once_as_bold() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "Fake bold", 11.0)
        .text(72.3, 100.0, "Fake bold", 11.0);
    b.block()
        .text(72.0, 140.0, "Exact dup", 11.0)
        .block()
        .text(72.0, 140.0, "Exact dup", 11.0);
    assert_eq!(md(b.finish()), "**Fake bold**\n\n\n**Exact dup**\n\n\n");
}

#[test]
fn a3_8_char_flag_bold_is_bold_but_fill_stroke_is_not() {
    assert_eq!(
        one_line(&[s("merged", 11.0).cflags(cf::FILLED | cf::BOLD)]),
        "**merged**\n\n\n"
    );
    assert_eq!(
        one_line(&[s("Tr2 bold", 11.0).cflags(cf::FILLED | cf::STROKED)]),
        "Tr2 bold\n\n\n"
    );
}

#[test]
fn a3_9_spaces_at_style_boundaries() {
    assert_eq!(
        one_line(&[
            s("bold", 11.0).bold(),
            s("italic", 11.0).italic(),
            s("plain", 11.0)
        ]),
        "**bold** _italic_ plain\n\n\n"
    );
    // Same style: concatenated without a space.
    assert_eq!(
        one_line(&[s("con", 11.0).bold(), s("cat", 12.0).bold()]),
        "**concat**\n\n\n"
    );
}

#[test]
fn a3_11_invisible_and_transparent_text() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.line(
        72.0,
        100.0,
        &[s("Invisible three", 11.0).cflags(0).alpha(0)],
    );
    b.block()
        .line(72.0, 140.0, &[s("Stroked one", 11.0).cflags(cf::STROKED)]);
    b.block()
        .line(72.0, 180.0, &[s("Transparent", 11.0).alpha(0)]);
    b.block().text(72.0, 220.0, "Normal zero", 11.0);
    let page = b.finish();
    assert_eq!(md(page.clone()), "Stroked one\n\n\nNormal zero\n\n\n");
    let o = Options {
        ignore_alpha: true,
        ..Options::default()
    };
    assert_eq!(
        md_with(&[PageData::new(page)], &o),
        "Stroked one\n\n\nTransparent\n\n\nNormal zero\n\n\n"
    );
}

fn linked(spans: &[S], from: Rect, uri: Option<&str>, page: Option<u32>) -> String {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.line(72.0, 100.0, spans);
    let mut p = PageData::new(b.finish());
    p.links = vec![Link {
        from,
        uri: uri.map(String::from),
        page,
    }];
    md_with(&[p], &Options::default())
}

#[test]
fn a8_1_the_whole_span_is_linked() {
    let words = "A link inside a longer sentence here.";
    // The link covers only "longer" (chars 16..22 at 5.5 pt each from x=72).
    let out = linked(
        &[s(words, 11.0)],
        Rect::new(160.0, 90.0, 193.0, 103.0),
        Some("https://ex.org/x"),
        None,
    );
    assert_eq!(out, format!("[{words}](https://ex.org/x)\n\n\n"));
}

#[test]
fn a8_2_link_sits_inside_style_markers() {
    let spans = [s("Pre ", 11.0), s("linked", 11.0).bold(), s(" post", 11.0)];
    let out = linked(
        &spans,
        Rect::new(95.0, 90.0, 127.0, 103.0),
        Some("https://ex.org/y"),
        None,
    );
    assert_eq!(out, "Pre **[linked](https://ex.org/y)** post\n\n\n");
}

#[test]
fn a8_3_mailto_passes_and_internal_links_add_nothing() {
    let r = Rect::new(70.0, 90.0, 200.0, 103.0);
    assert_eq!(
        linked(&[s("mail me", 11.0)], r, Some("mailto:a@b.c"), None),
        "[mail me](mailto:a@b.c)\n\n\n"
    );
    assert_eq!(
        linked(&[s("Go to page two.", 11.0)], r, None, Some(1)),
        "Go to page two.\n\n\n"
    );
}

/// Measured: separate runs (a gap of at least 0.1 em, a dropped space span, or other font flags)
/// are joined with one space even with equal markup (`ab cd`, `_deep_ _residual_`, Helvetica +
/// Times `ab cd`); touching spans with equal flags form one run whatever the font (`_fT_`,
/// CMMI10 + CMMI7 on adam p4).
#[test]
fn spans_apart_get_a_space_touching_fonts_share_a_run() {
    let it = |t: &str| s(t, 11.0).italic();
    assert_eq!(one_line(&[it("f"), it("T").font("CMMI7")]), "_fT_\n\n\n");
    // Negative control: 1.5 pt apart (> 0.1 em) they are two runs with a space.
    assert_eq!(
        one_line(&[it("f"), it("T").font("CMMI7").gap(1.5)]),
        "_f_ _T_\n\n\n"
    );
    assert_eq!(
        one_line(&[s("ab", 11.0), s("cd", 11.0).gap(1.5)]),
        "ab cd\n\n\n"
    );
    assert_eq!(
        one_line(&[s("ab", 11.0), s("cd", 11.0).gap(1.0)]),
        "abcd\n\n\n"
    );
}
