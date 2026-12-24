//! What `dict`, `blocks` and `words` report of boxes with no area (measured on generated PDFs):
//! `text` keeps every character, `dict` leaves out lines with an empty box and a line's trailing
//! spans with an empty box (a block left without lines reports the empty rectangle), `blocks`
//! ends such lines without a newline, `words` leaves out empty words.

mod support;

use leafmark::geom::Rect;
use leafmark::stext::{self, json, BlockKind, TextPage};
use leafmark::Mode;
use support::{extract, Page};

/// F1 Helvetica, F2 Courier whose `A` is U+0302, F3 Helvetica with zero-width digits.
fn page(content: &str) -> Vec<u8> {
    let mut p = Page::new(content);
    p.fonts.push((
        "F2",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /ToUnicode 8 0 R >>".into(),
    ));
    p.fonts.push((
        "F3",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 48 /LastChar 57 \
         /Widths [0 0 0 0 0 0 0 0 0 0] >>"
            .into(),
    ));
    p.extra_objects.push(support::stream(
        b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /T def \
          1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfchar <41> <0302> endbfchar \
          endcmap CMapName currentdict /CMap defineresource pop end end",
        "",
    ));
    p.bytes()
}

fn dict(pdf: Vec<u8>) -> (TextPage, Vec<Vec<String>>) {
    let t = extract(pdf, Mode::Dict).text;
    let mut out = String::new();
    json::write_dict(&t, false, &mut out);
    let mut lines = Vec::new();
    for b in &t.blocks {
        let BlockKind::Text(r) = &b.kind else {
            continue;
        };
        for l in t.lines[r.start as usize..r.end as usize].iter() {
            if let Some(spans) = t.dict_spans(l) {
                lines.push(
                    spans
                        .iter()
                        .map(|s| {
                            t.chars[s.chars.start as usize..s.chars.end as usize]
                                .iter()
                                .map(|c| c.c)
                                .collect()
                        })
                        .collect(),
                );
            }
        }
    }
    (t, lines)
}

#[test]
fn trailing_empty_span_is_left_out_but_a_middle_one_stays() {
    let (_, l) = dict(page(
        "BT /F1 12 Tf 100 700 Td (ab) Tj /F2 12 Tf (A) Tj /F1 12 Tf (c) Tj /F2 12 Tf (A) Tj ET",
    ));
    assert_eq!(l, [["ab", "\u{302}", " ", "c"]]);
}

#[test]
fn empty_lines_are_left_out_of_dict_but_not_text() {
    let pdf = page(
        "BT /F1 12 Tf 100 700 Td (ab) Tj 0 -14 Td /F3 12 Tf (6) Tj 0 -14 Td /F1 12 Tf (cd) Tj ET",
    );
    assert_eq!(support::text(pdf.clone()), "ab\n6\ncd\n");
    let (t, l) = dict(pdf);
    assert_eq!(l, [["ab"], ["cd"]]);
    assert_eq!(stext::blocks(&t, false, false)[0].text, "ab\n6cd\n");
}

#[test]
fn a_block_without_reported_lines_has_the_empty_rectangle() {
    let (t, l) = dict(page(
        "BT /F1 12 Tf 100 700 Td (ab) Tj ET BT /F3 12 Tf 100 600 Td (6) Tj ET",
    ));
    assert_eq!(l, [["ab"]]);
    assert_eq!(t.dict_block_bbox(&t.blocks[1]), Rect::EMPTY);
    let mut out = String::new();
    json::write_dict(&t, false, &mut out);
    assert!(out.contains(
        "{\"type\":0,\"number\":1,\"flags\":0,\"bbox\":[2147483500,2147483500,-2147483600,-2147483600],\"lines\":[]}"
    ));
    let b = stext::blocks(&t, false, false);
    assert_eq!(
        (b[1].text.as_str(), b[1].bbox.x0, b[1].bbox.x1),
        ("6", 100.0, 100.0)
    );
}

#[test]
fn empty_words_are_left_out() {
    let pdf = page("BT /F1 12 Tf 100 700 Td (ab ) Tj /F3 12 Tf (66) Tj /F1 12 Tf ( cd) Tj ET");
    let t = extract(pdf, Mode::Words).text;
    let w: Vec<String> = stext::words(&t, "", false)
        .into_iter()
        .map(|w| w.text)
        .collect();
    assert_eq!(w, ["ab", "cd"]);
}

#[test]
fn a_mark_takes_its_own_font_extent_at_the_previous_baseline_and_grows_the_line() {
    // Courier's mark raised by 5 pt between Helvetica letters (measured: y 80.816..95.804).
    let t = extract(
        page("BT /F1 12 Tf 100 700 Td (x) Tj 6 5 Td /F2 12 Tf (A) Tj /F1 12 Tf 0 -5 Td (yy) Tj ET"),
        Mode::Dict,
    )
    .text;
    let mark = t.spans[1].bbox;
    assert_eq!((mark.x0, mark.x1), (106.0, 106.0));
    assert!(
        (mark.y0 - 80.816).abs() < 1e-3 && (mark.y1 - 95.804).abs() < 1e-3,
        "{mark:?}"
    );
    assert!((t.lines[0].bbox.y1 - 95.804).abs() < 1e-3);
    let w = stext::words(&t, "", false);
    assert!((w[0].bbox.y1 - 95.804).abs() < 1e-3);
}
