//! Glyph positions follow the reference's f32 arithmetic bit for bit: the text matrix advances
//! per glyph and each origin comes from the glyph's rendering matrix. A `TJ -800` gap is exactly
//! the 0.8 em line-break threshold, so rounding alone decides it (llama2 p7, measured).

mod support;

use support::{text, Page};

/// TeXGyrePagella's widths for the letters used (from llama2's font), on a Helvetica name.
fn font() -> String {
    let ws = [
        ('B', 611),
        ('C', 709),
        ('L', 611),
        ('M', 946),
        ('S', 525),
        ('a', 500),
        ('d', 611),
        ('e', 479),
        ('h', 582),
        ('i', 287),
        ('l', 287),
        ('o', 546),
        ('t', 326),
        ('z', 500),
    ];
    let w: Vec<String> = (b'B'..=b'z')
        .map(|c| {
            ws.iter()
                .find(|x| x.0 == c as char)
                .map_or(0, |x| x.1)
                .to_string()
        })
        .collect();
    format!(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 66 /LastChar 122 \
         /Widths [{}] >>",
        w.join(" ")
    )
}

#[test]
fn tj_800_breaks_exactly_where_the_reference_rounds() {
    let c = "1 0 0 1 100.752 636.826 cm q .9 0 0 .9 0 0 cm 1 0 0 1 -100.752 -636.826 cm \
             BT /F1 9.9626 Tf 103.243 712.131 Td [(Model)-1833(Size)-800(Code)]TJ ET \
             BT /F1 9.9626 Tf 385.522 700 Td [(Mat)-15(h)-800(MML)45(L)]TJ ET Q";
    let mut p = Page::new(c);
    p.fonts[0].1 = font();
    assert_eq!(text(p.bytes()), "Model\nSize\nCode\nMath\nMMLL\n");
}
