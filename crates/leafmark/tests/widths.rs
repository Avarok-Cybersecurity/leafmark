//! Glyph widths are whole 1/1000 em, as the reference keeps them (measured on generated PDFs):
//! `/Widths`, `/W` and `/DW` round half up; `/MissingWidth` and Type 3 widths truncate.

mod support;

use leafmark::Mode;
use support::{extract, Page};

/// Advance widths (×10 at size 100, so in 1/1000 em) of the page's characters.
fn advances(p: &Page<'_>) -> Vec<f32> {
    let t = extract(p.bytes(), Mode::RawDict).text;
    t.chars
        .iter()
        .map(|c| ((c.bbox.x1 - c.bbox.x0) * 10.0 * 1000.0).round() / 1000.0)
        .collect()
}

#[test]
fn simple_widths_round_half_up() {
    let mut p = Page::new("BT /F1 100 Tf 10 700 Td (ABCDEFGH) Tj ET");
    p.fonts[0].1 = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 \
                    /LastChar 72 /Widths [500.4 500.5 500.6 499.5 250.25 250.75 333.333 10.5] >>"
        .into();
    assert_eq!(
        advances(&p),
        [500.0, 501.0, 501.0, 500.0, 250.0, 251.0, 333.0, 11.0]
    );
}

#[test]
fn missing_width_truncates() {
    let mut p = Page::new("BT /F1 100 Tf 10 700 Td (AB) Tj ET");
    p.fonts[0].1 = "<< /Type /Font /Subtype /Type1 /BaseFont /Foo /FirstChar 65 /LastChar 65 \
                    /Widths [400.5] /FontDescriptor 6 0 R >>"
        .into();
    p.extra_objects.push(
        b"<< /Type /FontDescriptor /FontName /Foo /Flags 32 /FontBBox [0 -200 1000 800] \
          /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /MissingWidth 300.9 >>"
            .to_vec(),
    );
    assert_eq!(advances(&p), [401.0, 300.0]);
}

#[test]
fn cid_widths_and_default_round_half_up() {
    let mut p = Page::new("BT /F1 100 Tf 10 700 Td <004100420043> Tj ET");
    p.fonts[0].1 = "<< /Type /Font /Subtype /Type0 /BaseFont /Foo /Encoding /Identity-H \
                    /DescendantFonts [6 0 R] >>"
        .into();
    p.extra_objects.push(
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Foo /CIDSystemInfo << /Registry (Adobe) \
          /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R /DW 600.5 \
          /W [65 [400.5 300.4]] >>"
            .to_vec(),
    );
    p.extra_objects.push(
        b"<< /Type /FontDescriptor /FontName /Foo /Flags 32 /FontBBox [0 -200 1000 800] \
          /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 >>"
            .to_vec(),
    );
    assert_eq!(advances(&p), [401.0, 300.0, 601.0]);
}

#[test]
fn type3_widths_truncate_after_the_font_matrix() {
    let mut p = Page::new("BT /F1 100 Tf 10 700 Td (ABC) Tj ET");
    p.fonts[0].1 = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [0.01 0 0 0.01 0 0] \
                    /CharProcs << /a 6 0 R >> /Encoding << /Type /Encoding /Differences [65 /a /a /a] >> \
                    /FirstChar 65 /LastChar 67 /Widths [40.07 40.15 0.29] >>"
        .into();
    p.extra_objects
        .push(support::stream(b"400 0 0 0 1 1 d1", ""));
    assert_eq!(advances(&p), [400.0, 401.0, 2.0]);
}

#[test]
fn standard_font_without_widths_falls_back_to_the_builtin_glyph_then_the_space() {
    // 73 /foo: not in the AFM, so the Standard glyph at 73 (`I`, 278); 105 /uni0057: the
    // Standard glyph at 105 (`i`, 222), not `W`; 128 and 160 have none: the space (278). The
    // descriptor's MissingWidth plays no part.
    let mut p = Page::new("BT /F1 100 Tf 10 700 Td (aIi\\200\\240) Tj ET");
    p.fonts[0].1 = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FontDescriptor 6 0 R \
                    /Encoding << /Differences [73 /foo 105 /uni0057] >> >>"
        .into();
    p.extra_objects.push(
        b"<< /Type /FontDescriptor /FontName /Helvetica /Flags 32 /FontBBox [0 -200 1000 800] \
          /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /MissingWidth 400 >>"
            .to_vec(),
    );
    assert_eq!(advances(&p), [556.0, 278.0, 222.0, 278.0, 278.0]);
}

#[test]
fn codes_outside_widths_take_missing_width_even_for_a_standard_font() {
    let mut p = Page::new("BT /F1 100 Tf 10 700 Td (aAb) Tj ET");
    p.fonts[0].1 = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 97 \
                    /LastChar 98 /Widths [500 500] >>"
        .into();
    assert_eq!(advances(&p), [500.0, 0.0, 500.0]);
}
