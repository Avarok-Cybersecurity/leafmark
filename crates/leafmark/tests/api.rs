//! The binding entry points in `leafmark::api`.

mod support;

use leafmark::api::{identify_headers, locate_span, markdown_toc, span_text, toc_header_level};
use leafmark::exec::Sequential;
use leafmark::markdown::{PageSelection, TocEntry, TocHeaders};
use leafmark::{ExtractOptions, Mode};

const TWO_SIZES: &str = "BT /F1 24 Tf 72 720 Td (Big Title) Tj ET\n\
     BT /F1 11 Tf 72 690 Td (body text that is long enough to be the body size) Tj ET\n\
     BT /F1 11 Tf 72 676 Td (second body line) Tj ET\n";

#[test]
fn identify_headers_scans_the_selected_pages() {
    let doc = support::open(support::Page::new(TWO_SIZES).bytes());
    let all = identify_headers(&doc, &PageSelection::All, 12.0, 6, &Sequential).unwrap();
    assert_eq!(all.header_id(), &[(24, 1)]);
    assert_eq!(all.body_limit, 23);
    let high = identify_headers(&doc, &PageSelection::All, 30.0, 6, &Sequential).unwrap();
    assert!(high.header_id().is_empty());
    let neg = identify_headers(&doc, &PageSelection::List(vec![-1]), 12.0, 6, &Sequential);
    assert_eq!(neg.unwrap().header_id(), &[(24, 1)]);
}

#[test]
fn identify_headers_refuses_bad_arguments_with_the_targets_messages() {
    let doc = support::open(support::Page::new(TWO_SIZES).bytes());
    let e = identify_headers(&doc, &PageSelection::All, 12.0, 7, &Sequential).unwrap_err();
    assert!(e
        .to_string()
        .contains("max_levels must be an integer between 1 and 6"));
    let e = identify_headers(&doc, &PageSelection::List(vec![3]), 12.0, 6, &Sequential);
    assert_eq!(e.unwrap_err().to_string(), "page 3 not in document");
}

#[test]
fn toc_header_level_matches_titles_on_their_page() {
    let toc = [TocEntry {
        level: 2,
        title: "Big  Title".into(),
        page: 1,
    }];
    let h = TocHeaders::new(&toc);
    assert_eq!(toc_header_level(&h, 0, " Big Title "), 2);
    assert_eq!(toc_header_level(&h, 1, "Big Title"), 0);
    assert_eq!(toc_header_level(&h, 0, "Other"), 0);
    assert_eq!(toc_header_level(&h, 0, ""), 0);
}

#[test]
fn locate_span_finds_block_line_and_direction() {
    let page = support::extract(support::Page::new(TWO_SIZES).bytes(), Mode::Dict).text;
    let last = page.spans.len() as u32 - 1;
    let first = locate_span(&page, 0).unwrap();
    assert_eq!((first.block, first.line), (0, 0));
    assert_eq!((first.dir.x, first.dir.y), (1.0, 0.0));
    let place = locate_span(&page, last).unwrap();
    let block = page
        .blocks
        .iter()
        .find(|b| b.number == place.block)
        .unwrap();
    assert!(block.bbox.y1 >= page.spans[last as usize].bbox.y1 - 0.01);
    assert_eq!(span_text(&page, &page.spans[0]), "Big Title");
    assert!(locate_span(&page, last + 1).is_none());
}

#[test]
fn markdown_toc_is_empty_without_an_outline() {
    let doc = support::open(support::Page::new(TWO_SIZES).bytes());
    assert!(markdown_toc(&doc).unwrap().is_empty());
    let _ = ExtractOptions::for_mode(Mode::Text);
}
