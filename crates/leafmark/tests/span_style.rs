//! Span attributes as the reference reports them (each case measured black-box).

mod support;

use leafmark::stext::model::Span;
use leafmark::Mode;
use support::{extract, stream, Page};

fn first_spans(p: &Page<'_>) -> Vec<Span> {
    extract(p.bytes(), Mode::Dict).text.spans
}

fn with_font(content: &str, font: &str) -> Vec<Span> {
    let mut p = Page::new(content);
    p.fonts = vec![("F1", font.into())];
    first_spans(&p)
}

fn unembedded(base: &str, fd: Option<&str>) -> (u32, u32) {
    let mut p = Page::new("BT /F1 10 Tf 100 700 Td (ab) Tj ET");
    let fd_ref = fd
        .map(|_| format!("/FontDescriptor {} 0 R", p.first_extra()))
        .unwrap_or_default();
    p.fonts = vec![("F1", format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding {fd_ref} >>"))];
    if let Some(fd) = fd {
        p.extra_objects
            .push(format!("<< /Type /FontDescriptor /FontName /{base} {fd} >>").into_bytes());
    }
    let s = &first_spans(&p)[0];
    (s.flags, s.char_flags)
}

#[test]
fn style_flags_of_unembedded_fonts() {
    assert_eq!(unembedded("Helvetica-Bold", None), (16, 24));
    assert_eq!(unembedded("Times-BoldItalic", None), (22, 24));
    assert_eq!(unembedded("Courier", None), (8, 16));
    assert_eq!(unembedded("Foo-Heavy", None), (4, 16));
    assert_eq!(unembedded("FooBold", None), (20, 24));
    assert_eq!(unembedded("Foo-Oblique", None), (6, 16));
    assert_eq!(unembedded("Foo", Some("/Flags 32")), (0, 16));
    assert_eq!(unembedded("Foo", Some("/Flags 34")), (4, 16));
    assert_eq!(unembedded("Foo", Some("/Flags 262176")), (16, 24));
    assert_eq!(
        unembedded("Foo", Some("/Flags 32 /FontWeight 700 /ItalicAngle -12")),
        (0, 16)
    );
}

#[test]
fn superscript_is_a_rise_above_the_line_start() {
    let sup = |size: f32, rise: f32| {
        let s = with_font(
            &format!("BT /F1 11 Tf 100 700 Td (x) Tj /F1 {size} Tf {rise} Ts (2) Tj ET"),
            support::HELVETICA,
        );
        s.iter().map(|s| s.flags & 1).collect::<Vec<_>>()
    };
    assert_eq!(sup(7.0, 0.6), vec![0, 0]);
    assert_eq!(sup(7.0, 0.8), vec![0, 1]);
    assert_eq!(sup(11.0, 1.0), vec![0]);
    assert_eq!(sup(11.0, 1.5), vec![0, 1]);
    let low = with_font(
        "BT /F1 7 Tf 100 703 Td (2) Tj /F1 11 Tf 0 -3 Td (x) Tj ET",
        support::HELVETICA,
    );
    assert!(low.iter().all(|s| s.flags & 1 == 0));
}

#[test]
fn embedded_type1_without_ascent_uses_the_default_metrics() {
    let mut p = Page::new("BT /F1 10 Tf 100 700 Td (a) Tj ET");
    let fd = p.first_extra();
    p.fonts = vec![(
        "F1",
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+Foo /FirstChar 97 /LastChar 97 \
        /Widths [500] /FontDescriptor {fd} 0 R >>"
        ),
    )];
    p.extra_objects.push(
        format!(
            "<< /Type /FontDescriptor /FontName /ABCDEF+Foo /Flags 4 /Ascent 0 /Descent 0 \
        /FontBBox [0 -419 1000 1212] /FontFile {} 0 R >>",
            fd + 1
        )
        .into_bytes(),
    );
    p.extra_objects.push(stream(
        b"%!PS-AdobeFont-1.0: Foo\n",
        "/Length1 24 /Length2 0 /Length3 0",
    ));
    let s = &first_spans(&p)[0];
    assert_eq!((s.ascender, s.descender), (0.8, -0.2));
}
