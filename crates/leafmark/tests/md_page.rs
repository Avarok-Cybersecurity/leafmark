//! Spec 02 A7 (images), A9 (what text counts), A10 (columns), and the document-level API.
mod page_builder;

use leafmark::geom::Rect;
use leafmark::markdown::{
    to_markdown, DocumentInput, Error, Margins, Options, PageInput, Sequential,
};
use leafmark::stext::model::ImageInfo;
use page_builder::*;

fn image(bbox: Rect) -> ImageInfo {
    ImageInfo {
        bbox,
        width: 64,
        height: 64,
        bpc: 8,
        colorspace: 3,
        cs_name: "DeviceRGB".into(),
        transform: [0.0; 6],
        xref: 5,
    }
}

fn run(p: &PageData, images: &[ImageInfo], o: &Options) -> String {
    let inputs = [PageInput {
        number: 0,
        rotation: p.rotation,
        text: &p.text,
        drawings: &p.drawings,
        links: &p.links,
        images,
    }];
    to_markdown(
        &DocumentInput {
            pages: &inputs,
            toc: &[],
        },
        o,
        &Sequential,
    )
    .unwrap()
}

fn two_lines() -> PageData {
    let mut b = PageBuilder::new(595.0, 842.0);
    b.text(72.0, 100.0, "Body text", 11.0)
        .block()
        .text(110.0, 300.0, "Text over image", 11.0);
    PageData::new(b.finish())
}

#[test]
fn a7_1_a7_4_images_add_nothing_and_hide_text_over_them() {
    let p = two_lines();
    let out = run(
        &p,
        &[image(Rect::new(100.0, 250.0, 400.0, 400.0))],
        &Options::default(),
    );
    assert_eq!(out, "Body text\n\n\n");
    let o = Options {
        ignore_images: true,
        ..Options::default()
    };
    assert!(
        run(&p, &[image(Rect::new(100.0, 250.0, 400.0, 400.0))], &o).contains("Text over image")
    );
}

#[test]
fn a7_5_small_images_are_ignored() {
    let out = run(
        &two_lines(),
        &[image(Rect::new(108.0, 290.0, 128.0, 310.0))],
        &Options::default(),
    );
    assert!(out.contains("Text over image"), "{out:?}");
}

#[test]
fn image_writing_is_reported_unsupported() {
    let o = Options {
        write_images: true,
        ..Options::default()
    };
    let inputs: [PageInput<'_>; 0] = [];
    let e = to_markdown(
        &DocumentInput {
            pages: &inputs,
            toc: &[],
        },
        &o,
        &Sequential,
    )
    .unwrap_err();
    assert!(matches!(e, Error::Unsupported(_)));
}

#[test]
fn a9_1_rotated_pages_keep_only_counter_rotated_text() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "unrotated text", 11.0);
    b.block()
        .dir(0.0, -1.0)
        .text(100.0, 500.0, "page rot 90 text rot 90", 11.0);
    let mut p = PageData::new(b.finish());
    assert_eq!(run(&p, &[], &Options::default()), "unrotated text\n\n\n");
    p.rotation = 90;
    assert_eq!(
        run(&p, &[], &Options::default()),
        "page rot 90 text rot 90\n\n\n"
    );
}

#[test]
fn a9_6_margins_crop_the_page() {
    let mut b = PageBuilder::new(595.0, 842.0);
    b.text(72.0, 30.0, "Header", 11.0)
        .block()
        .text(72.0, 400.0, "Middle", 11.0)
        .block()
        .text(72.0, 825.0, "Footer", 11.0);
    let p = PageData::new(b.finish());
    let o = Options {
        margins: Margins::uniform(50.0),
        ..Options::default()
    };
    assert_eq!(run(&p, &[], &o), "Middle\n\n\n");
    assert_eq!(
        Margins::from_values(&[10.0, 20.0]).unwrap(),
        Margins::top_bottom(10.0, 20.0)
    );
    assert!(Margins::from_values(&[1.0, 2.0, 3.0]).is_err());
}

#[test]
fn a9_7_background_colour_text_is_dropped_only_with_a_background() {
    let mut b = PageBuilder::new(595.0, 842.0);
    b.line(72.0, 100.0, &[s("white words", 11.0).color(0xffffff)])
        .block()
        .text(72.0, 200.0, "black words", 11.0);
    let mut p = PageData::new(b.finish());
    assert_eq!(
        run(&p, &[], &Options::default()),
        "white words\n\n\nblack words\n\n\n"
    );
    p.drawings = vec![fill_rect(Rect::new(0.0, 0.0, 595.0, 842.0), 0xffffff)];
    assert_eq!(run(&p, &[], &Options::default()), "black words\n\n\n");
    let o = Options {
        detect_bg_color: false,
        ..Options::default()
    };
    assert!(run(&p, &[], &o).starts_with("white words"));
}

#[test]
fn a10_columns_header_and_footer() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 60.0, "Running Header Text", 11.0);
    b.block();
    for k in 0..3 {
        b.text(
            72.0,
            100.0 + 14.0 * k as f32,
            &format!("Col1 line {}", k + 1),
            11.0,
        );
    }
    b.block();
    for k in 0..3 {
        b.text(
            320.0,
            100.0 + 14.0 * k as f32,
            &format!("Col2 line {}", k + 1),
            11.0,
        );
    }
    b.block().text(290.0, 760.0, "Page 1", 11.0);
    let out = run(&PageData::new(b.finish()), &[], &Options::default());
    assert_eq!(
        out,
        "Running Header Text\n\n\nCol1 line 1\nCol1 line 2\nCol1 line 3\n\n\n\nCol2 line 1\nCol2 line 2\nCol2 line 3\n\n\nPage 1\n\n\n"
    );
}
