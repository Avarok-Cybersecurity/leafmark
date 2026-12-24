//! Spec 02 A1 (headers) and the worked example A12.
mod page_builder;

use leafmark::markdown::{HdrInfo, Options};
use page_builder::*;

const FOX: &str = "The quick brown fox jumps over the lazy dog near the river bank today.";

fn body3(b: &mut PageBuilder, y: f32) {
    b.block();
    for k in 0..3 {
        b.text(72.0, y + 14.0 * k as f32, FOX, 11.0);
    }
}

fn headings_page() -> leafmark::stext::model::TextPage {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 80.0, "Title Size 24", 24.0);
    body3(&mut b, 110.0);
    b.block().text(72.0, 165.0, "Heading Size 18", 18.0);
    body3(&mut b, 195.0);
    b.block().text(72.0, 250.0, "Sub Size 14", 14.0);
    body3(&mut b, 275.0);
    b.block().text(72.0, 330.0, "Minor Size 13", 13.0);
    body3(&mut b, 355.0);
    b.block().text(72.0, 420.0, "Small note size 8", 8.0);
    b.block().text(72.0, 440.0, "Tiny size 2 text", 2.0);
    b.finish()
}

#[test]
fn a12_worked_example() {
    let fox3 = format!("{FOX}\n{FOX}\n{FOX}\n");
    let want = format!(
        "# Title Size 24\n\n{fox3}## Heading Size 18\n\n\n{fox3}### Sub Size 14\n\n\n{fox3}#### Minor Size 13\n\n\n{fox3}\n\nSmall note size 8\n\n\nTiny size 2 text\n\n\n"
    );
    assert_eq!(md(headings_page()), want);
}

#[test]
fn a1_1_whole_document_is_scanned_even_for_a_page_subset() {
    // Page 1 holds six larger sizes, so page 0's 14 pt line is not a header.
    let mut p0 = PageBuilder::new(612.0, 792.0);
    p0.text(72.0, 80.0, "Fourteen", 14.0)
        .block()
        .text(72.0, 120.0, FOX, 11.0);
    let mut p1 = PageBuilder::new(612.0, 792.0);
    for (k, size) in [30.0, 28.0, 26.0, 24.0, 22.0, 20.0].iter().enumerate() {
        p1.block().text(72.0, 80.0 + 60.0 * k as f32, "Big", *size);
    }
    p1.block().text(72.0, 500.0, FOX, 11.0);
    let pages = [PageData::new(p0.finish()), PageData::new(p1.finish())];
    let o = Options {
        pages: leafmark::markdown::PageSelection::List(vec![0]),
        ..Options::default()
    };
    let out = md_with(&pages, &o);
    assert!(out.starts_with("Fourteen\n"), "{out:?}");
}

#[test]
/// Measured against the reference (spec 02 A1.5 said "first span"): the line's largest run
/// decides, so `small `(11) + `BIG`(20) is a header too. A line of body-size spans is not.
fn a1_5_largest_run_decides_the_level() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.line(72.0, 80.0, &[s("small ", 11.0), s("BIG", 20.0).gap(5.0)]);
    b.block()
        .line(72.0, 140.0, &[s("BIG2 ", 20.0), s("small2", 11.0)]);
    b.block()
        .text(72.0, 200.0, FOX, 11.0)
        .text(72.0, 214.0, FOX, 11.0);
    let out = md(b.finish());
    // Both lines are level 1, so they join (A1.7), as `mid BIG` + `BIG` did in the probe.
    assert!(out.starts_with("# small BIG BIG2 small2\n"), "{out:?}");
    assert!(!out.contains("# The"), "{out:?}");
}

/// A run of touching spans in one font counts with its first span's size (bahdanau's small-caps
/// title: `BY`(13.8) + ` J`(17.2) + `OINTLY`(13.8) is a `###` line).
#[test]
fn a1_5_a_run_counts_with_its_first_span_size() {
    let small_caps = |j_bold: bool| {
        let mut b = PageBuilder::new(612.0, 792.0);
        b.line(
            72.0,
            80.0,
            &[
                s("BY", 14.0),
                if j_bold {
                    s("J", 20.0).bold()
                } else {
                    s("J", 20.0).font("CMR17")
                },
                s("OINTLY", 14.0),
            ],
        );
        b.block().text(72.0, 140.0, "Big", 20.0);
        b.block()
            .text(72.0, 200.0, FOX, 11.0)
            .text(72.0, 214.0, FOX, 11.0);
        md(b.finish())
    };
    // Fonts may differ inside a run; equal flags is what joins touching spans.
    assert!(small_caps(false).starts_with("## BYJOINTLY\n"));
    // Negative control: with other flags the 20 pt `J` is a run of its own and decides.
    let out = small_caps(true);
    assert!(out.starts_with("# BY"), "{out:?}");
}

#[test]
fn a1_6_bold_alone_is_no_header_but_headers_keep_styling() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.line(72.0, 80.0, &[s("Bold Body Heading", 11.0).bold()]);
    b.block()
        .line(72.0, 140.0, &[s("Attention Is All You Need", 17.0).bold()]);
    b.block().text(72.0, 200.0, FOX, 11.0);
    let out = md(b.finish());
    assert!(out.starts_with("**Bold Body Heading**\n"), "{out:?}");
    assert!(out.contains("# **Attention Is All You Need**\n"), "{out:?}");
}

#[test]
fn a1_7_same_level_lines_of_a_block_join_and_levels_stay_apart() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 80.0, "Two line heading first part", 18.0)
        .text(72.0, 100.0, "second part of heading", 18.0);
    b.block()
        .text(72.0, 160.0, "Header A", 24.0)
        .text(72.0, 185.0, "Header B smaller", 18.0);
    b.block().text(72.0, 230.0, FOX, 11.0);
    let out = md(b.finish());
    assert!(
        out.starts_with("## Two line heading first part second part of heading\n"),
        "{out:?}"
    );
    assert!(
        out.contains("\n# Header A\n## Header B smaller\n"),
        "{out:?}"
    );
}

#[test]
fn a1_8_no_blank_line_before_a_header_after_body() {
    let out = md(headings_page());
    assert!(out.contains("today.\n## Heading Size 18"), "{out:?}");
}

#[test]
fn a1_9_disabled_headers() {
    let o = Options {
        hdr_info: HdrInfo::Disabled,
        ..Options::default()
    };
    let out = md_with(&[PageData::new(headings_page())], &o);
    assert!(!out.contains('#'), "{out:?}");
    assert!(out.starts_with("Title Size 24\n"), "{out:?}");
}

#[test]
fn a1_9_custom_header_source() {
    struct Big;
    impl leafmark::markdown::HeaderSource for Big {
        fn header_level(&self, span: leafmark::markdown::SpanRef<'_>) -> u8 {
            if span.size() > 20.0 {
                3
            } else {
                0
            }
        }
    }
    let o = Options {
        hdr_info: HdrInfo::Custom(std::sync::Arc::new(Big)),
        ..Options::default()
    };
    let out = md_with(&[PageData::new(headings_page())], &o);
    assert!(out.starts_with("### Title Size 24\n"), "{out:?}");
    assert!(out.contains("\nHeading Size 18\n"), "{out:?}");
}

#[test]
fn a1_10_toc_headers() {
    use leafmark::doc::TocDest;
    use leafmark::markdown::{to_markdown, DocumentInput, PageInput, Sequential, TocEntry};
    let page = headings_page();
    let inputs = [PageInput {
        number: 0,
        rotation: 0,
        text: &page,
        drawings: &[],
        links: &[],
        images: &[],
    }];
    let toc = [TocEntry {
        level: 2,
        title: "Sub Size 14".into(),
        page: 1,
        dest: TocDest {
            kind: 1,
            xref: 0,
            page: 0,
            to: None,
            zoom: 0.0,
            named: None,
        },
    }];
    let o = Options {
        hdr_info: HdrInfo::Toc,
        ..Options::default()
    };
    let out = to_markdown(
        &DocumentInput {
            pages: &inputs,
            toc: &toc,
        },
        &o,
        &Sequential,
    )
    .unwrap();
    assert!(out.contains("\n## Sub Size 14\n"), "{out:?}");
    assert!(out.starts_with("Title Size 24\n"), "{out:?}");
}
