//! Generated PDFs against the reference's observed `get_text` output (spec 05 and the measured
//! grouping rules in docs/design/10-extraction.md).

mod support;

use support::{spans, text, text_of, Page};

#[test]
fn ligature_glyph_names_are_kept() {
    let mut p = Page::new(r"BT /F1 12 Tf 72 700 Td (\256nd \257ow e\260cient) Tj ET");
    p.fonts[0].1 = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << \
        /BaseEncoding /WinAnsiEncoding /Differences [174 /fi /fl /ffi] >> >>"
        .into();
    assert_eq!(text(p.bytes()), "\u{FB01}nd \u{FB02}ow e\u{FB03}cient\n");
}

#[test]
fn soft_hyphen_reads_as_hyphen() {
    assert_eq!(
        text_of(r"BT /F1 12 Tf 72 700 Td (co\255) Tj 0 -14 Td (operate soft) Tj ET"),
        "co-\noperate soft\n"
    );
}

#[test]
fn char_spacing_inserts_spaces() {
    assert_eq!(
        text_of("BT /F1 12 Tf 3 Tc 72 700 Td (Char spaced) Tj ET"),
        "C h a r s p a c e d\n"
    );
}

#[test]
fn word_spacing_breaks_lines() {
    assert_eq!(
        text_of("BT /F1 12 Tf 20 Tw 72 700 Td (Word spaced text) Tj ET"),
        "Word \nspaced \ntext\n"
    );
}

#[test]
fn render_mode_seven_is_never_text() {
    let c = "BT /F1 12 Tf 3 Tr 72 700 Td (Invisible three) Tj 1 Tr 0 -20 Td (Stroked one) Tj \
             7 Tr 0 -20 Td (Clip seven) Tj 0 Tr 0 -20 Td (Normal zero) Tj ET";
    assert_eq!(text_of(c), "Invisible three\nStroked one\nNormal zero\n");
}

#[test]
fn text_outside_the_cropbox_is_absent() {
    let mut p =
        Page::new("BT /F1 12 Tf 72 100 Td (below) Tj ET BT /F1 12 Tf 700 600 Td (right) Tj ET");
    p.page_extra = "/CropBox [0 300 612 792]";
    assert_eq!(text(p.bytes()), "");
}

#[test]
fn clip_path_removes_glyphs() {
    let c = "q 300 650 100 20 re W n BT /F1 12 Tf 250 655 Td (Clipped away partially) Tj ET Q";
    assert_eq!(text_of(c), "away partially\n");
}

#[test]
fn undefined_winansi_code_passes_through() {
    assert_eq!(
        text_of(r"BT /F1 12 Tf 72 700 Td (tab\011here) Tj ET"),
        "tab\there\n"
    );
}

#[test]
fn winansi_specials() {
    assert_eq!(
        text_of(r"BT /F1 12 Tf 72 700 Td (\200 \223q\224 \226 \205 \351 \337) Tj ET"),
        "€ “q” – … é ß\n"
    );
}

#[test]
fn symbol_builtin_encoding() {
    let mut p = Page::new("BT /F1 12 Tf 72 700 Td (abgpS) Tj ET");
    p.fonts[0].1 = "<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>".into();
    assert_eq!(text(p.bytes()), "αβγπΣ\n");
}

#[test]
fn macroman_and_standard_encodings() {
    let mut p = Page::new(r"BT /F1 12 Tf 72 700 Td (\216\245\322\323) Tj ET");
    p.fonts[0].1 =
        "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /MacRomanEncoding >>"
            .into();
    assert_eq!(text(p.bytes()), "é•“”\n");
    let mut p = Page::new(r"BT /F1 12 Tf 72 700 Td (\047\140\244) Tj ET");
    p.fonts[0].1 = "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman >>".into();
    assert_eq!(text(p.bytes()), "’‘⁄\n");
}

#[test]
fn form_xobject_is_placed_by_its_cm() {
    let mut p =
        Page::new("BT /F1 12 Tf 72 700 Td (Before form) Tj ET q 1 0 0 1 72 500 cm /Fx Do Q");
    p.resources_extra = "/XObject << /Fx 6 0 R >>";
    p.extra_objects.push(support::stream(
        b"BT /F1 12 Tf 10 0 Td (In form) Tj ET",
        "/Type /XObject /Subtype /Form /BBox [0 0 300 50] /Resources << /Font << /F1 5 0 R >> >>",
    ));
    assert_eq!(text(p.bytes()), "Before form\nIn form\n");
}

#[test]
fn actual_text_replaces_glyphs() {
    let c = "BT /F1 12 Tf 72 700 Td /Span << /ActualText (REPLACED) >> BDC (original) Tj EMC ET";
    assert_eq!(text_of(c), "REPLACED\n");
}

#[test]
fn structure_element_actual_text_applies_by_mcid() {
    let c = "BT /F1 10 Tf 100 700 Td /Span <</MCID 0>> BDC (abc) Tj EMC ( ) Tj /Span <</MCID 1>> BDC (def) Tj EMC ET";
    let mut p = Page::new(c);
    p.catalog_extra = "/StructTreeRoot 6 0 R";
    p.page_extra = "/StructParents 0";
    p.extra_objects = vec![
        b"<< /Type /StructTreeRoot /K 9 0 R /ParentTree << /Nums [0 [7 0 R 8 0 R]] >> >>".to_vec(),
        b"<< /S /Span /P 9 0 R /K 0 /Pg 3 0 R /ActualText (XY) >>".to_vec(),
        b"<< /S /Span /P 9 0 R /K 1 /Pg 3 0 R >>".to_vec(),
        b"<< /S /Document /K [7 0 R 8 0 R] /P 6 0 R >>".to_vec(),
    ];
    assert_eq!(text(p.bytes()), "XY def\n");
}

#[test]
fn empty_content_gives_empty_text() {
    assert_eq!(text_of(""), "");
}

#[test]
fn gap_spaces_and_line_breaks() {
    let tj = |v: u32| {
        text_of(&format!(
            "BT /F1 10 Tf 100 700 Td [(Hello) -{v} (World)] TJ ET"
        ))
    };
    assert_eq!(tj(140), "HelloWorld\n");
    assert_eq!(tj(150), "Hello World\n");
    assert_eq!(tj(790), "Hello World\n");
    assert_eq!(tj(800), "Hello\nWorld\n");
}

#[test]
fn no_gap_space_after_symbols() {
    let mut p = Page::new(r"BT /F1 10 Tf 100 700 Td [(\055) -300 (a) -300] TJ /F2 10 Tf (o) Tj ET");
    p.fonts[0].1 = "<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>".into();
    p.fonts.push(("F2", support::HELVETICA.into()));
    // No space after the minus sign (U+2212); one after alpha (Greek allows it).
    assert_eq!(text(p.bytes()), "−α o\n");
}

#[test]
fn large_gaps_are_their_own_span() {
    let p = Page::new("BT /F1 10 Tf 100 700 Td [(will)-312(be)-180(smaller)] TJ ET");
    assert_eq!(spans(p.bytes()), vec![vec!["will", " ", "be smaller"]]);
}

#[test]
fn combining_marks_join_the_previous_character() {
    let mut p =
        Page::new(r"BT /F1 10 Tf 100 700 Td (abc) Tj ET BT /F2 10 Tf 150 720 Td (\001) Tj ET");
    p.fonts.push((
        "F2",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 1 /LastChar 1 \
        /Widths [0] /Encoding << /Differences [1 /uni0302] >> >>"
            .into(),
    ));
    assert_eq!(text(p.bytes()), "ab\u{63}\u{302}\n");
}

#[test]
fn overprinted_repeat_is_dropped() {
    let one = |dx: f32| {
        text_of(&format!(
            "BT /F1 10 Tf 100 700 Td (a)Tj ET BT /F1 10 Tf {} 700 Td (a)Tj ET",
            100.0 + dx
        ))
    };
    assert_eq!(one(0.9), "a\n");
    assert_eq!(one(1.1), "aa\n");
}

#[test]
fn vertical_tolerance_is_eight_tenths_of_the_smaller_size() {
    let pair = |dy: f32| {
        text_of(&format!(
            "BT /F1 20 Tf 100 700 Td (Big)Tj ET BT /F1 10 Tf 131.1 {} Td (s)Tj ET",
            700.0 - dy
        ))
    };
    assert_eq!(pair(7.9), "Big s\n");
    assert_eq!(pair(8.1), "Big\ns\n");
}

#[test]
fn block_continues_only_for_lines_starting_no_further_right() {
    let two = |x2: f32| {
        let p = Page::new(Box::leak(
            format!("BT /F1 10 Tf 100 700 Td (one) Tj ET BT /F1 10 Tf {x2} 688 Td (two) Tj ET")
                .into_boxed_str(),
        ));
        support::extract(p.bytes(), leafmark::Mode::Dict)
            .text
            .blocks
            .len()
    };
    assert_eq!(two(100.4), 1);
    assert_eq!(two(101.0), 2);
    assert_eq!(two(60.0), 1);
}

#[test]
fn clipped_space_is_tested_by_its_baseline() {
    let at = |t: &str| {
        text_of(Box::leak(
            format!(
                "q 16.74 171.96 12.9 425.579 re W n BT /F1 1 Tf 0 -9 9 0 16 384.72 Tm ({t})Tj ET Q"
            )
            .into_boxed_str(),
        ))
    };
    assert_eq!(at(" "), "");
    assert_eq!(at("a"), "a\n");
}
