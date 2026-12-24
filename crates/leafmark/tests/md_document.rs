//! The document-level API: page selection, page chunks, words.
mod page_builder;

use leafmark::geom::Rect;
use leafmark::markdown::{
    to_markdown, to_page_chunks, DocumentInput, Options, PageInput, PageSelection, Sequential,
};
use page_builder::*;

#[test]
fn pages_keep_order_and_duplicates_and_reject_out_of_range() {
    let mk = |t: &str| {
        let mut b = PageBuilder::new(612.0, 792.0);
        b.text(72.0, 100.0, t, 11.0);
        PageData::new(b.finish())
    };
    let pages = [mk("zero"), mk("one"), mk("two")];
    let o = Options {
        pages: PageSelection::List(vec![2, 0, 0, -1]),
        ..Options::default()
    };
    assert_eq!(
        md_with(&pages, &o),
        "two\n\n\nzero\n\n\nzero\n\n\ntwo\n\n\n"
    );
    let inputs: Vec<PageInput<'_>> = pages
        .iter()
        .map(|p| PageInput {
            number: 0,
            rotation: 0,
            text: &p.text,
            drawings: &[],
            links: &[],
            images: &[],
        })
        .collect();
    let bad = Options {
        pages: PageSelection::List(vec![3]),
        ..Options::default()
    };
    let e = to_markdown(
        &DocumentInput {
            pages: &inputs,
            toc: &[],
        },
        &bad,
        &Sequential,
    )
    .unwrap_err();
    assert_eq!(e.to_string(), "page 3 not in document");
}

#[test]
fn extract_words_gives_words_in_output_order_and_forces_chunks() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(320.0, 100.0, "right col", 11.0)
        .block()
        .text(72.0, 100.0, "left side words", 11.0);
    let p = b.finish();
    let inputs = [PageInput {
        number: 0,
        rotation: 0,
        text: &p,
        drawings: &[],
        links: &[],
        images: &[],
    }];
    let o = Options {
        extract_words: true,
        ..Options::default()
    };
    let r = o.resolve().unwrap();
    assert!(r.page_chunks && r.ignore_code);
    let chunks = to_page_chunks(
        &DocumentInput {
            pages: &inputs,
            toc: &[],
        },
        &o,
        &Sequential,
    )
    .unwrap();
    let w: Vec<(&str, u32, u32, u32)> = chunks[0]
        .words
        .iter()
        .map(|w| (w.text.as_str(), w.block_no, w.line_no, w.word_no))
        .collect();
    assert_eq!(
        w,
        [
            ("left", 1, 0, 0),
            ("side", 1, 0, 1),
            ("words", 1, 0, 2),
            ("right", 0, 0, 0),
            ("col", 0, 0, 1)
        ]
    );
    assert_eq!(
        chunks[0].words[0].bbox,
        Rect::new(72.0, 100.0 - 1.075 * 11.0, 94.0, 100.0 + 0.299 * 11.0)
    );
}
