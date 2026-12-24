//! Document-level behaviour: opening, passwords, metadata, page counts, errors, executors.

mod support;

use std::sync::Arc;

use leafmark::exec::{Executor, Sequential};
use leafmark::{Document, Error, ExtractOptions, Mode};
use support::Page;

fn fixture(name: &str) -> Arc<[u8]> {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    Arc::from(std::fs::read(p).expect("fixture"))
}

#[test]
fn empty_and_non_pdf_inputs_are_errors() {
    assert!(matches!(
        Document::from_bytes(Arc::from(Vec::new())),
        Err(Error::EmptyInput)
    ));
    assert!(matches!(
        Document::from_bytes(Arc::from(b"hello".to_vec())),
        Err(Error::NotPdf)
    ));
}

#[test]
fn page_out_of_range_is_an_error() {
    let d = support::open(Page::new("").bytes());
    assert_eq!(d.page_count(), 1);
    let e = d
        .extract_page(1, &ExtractOptions::for_mode(Mode::Text))
        .unwrap_err();
    assert!(matches!(e, Error::PageOutOfRange { index: 1, count: 1 }));
}

#[test]
fn zero_page_document() {
    let objs = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
    ];
    let d = support::open(support::assemble(&objs));
    assert_eq!(d.page_count(), 0);
    assert!(d.toc().expect("toc").is_empty());
}

#[test]
fn password_protected_aes256() {
    let mut d = Document::from_bytes(fixture("aes256.pdf")).expect("open");
    assert!(d.needs_pass());
    assert!(d.is_encrypted());
    assert!(d.metadata().is_none());
    assert!(matches!(
        d.extract_page(0, &ExtractOptions::for_mode(Mode::Text)),
        Err(Error::Encrypted)
    ));
    assert_eq!(d.authenticate("bad"), 0);
    assert_eq!(d.authenticate("user"), 2);
    assert!(!d.is_encrypted());
    assert!(d.needs_pass(), "needs_pass stays true after authentication");
    let m = d.metadata().expect("metadata");
    assert_eq!(m.title, "Locked");
    assert_eq!(m.encryption.as_deref(), Some("Standard V5 R6 256-bit AES"));
    let page = d
        .extract_page(0, &ExtractOptions::for_mode(Mode::Text))
        .expect("page");
    assert_eq!(
        leafmark::stext::text(&page.text, false, false),
        "Secret text\n"
    );
}

#[test]
fn password_protected_rc4_owner_password() {
    let mut d = Document::from_bytes(fixture("rc4-128.pdf")).expect("open");
    assert!(d.needs_pass());
    assert_eq!(d.authenticate("owner"), 4);
    assert_eq!(
        d.metadata().expect("metadata").encryption.as_deref(),
        Some("Standard V2 R3 128-bit RC4")
    );
}

#[test]
fn empty_user_password_opens_directly() {
    let d = Document::from_bytes(fixture("rc4-40-empty-user.pdf")).expect("open");
    assert!(!d.needs_pass());
    assert!(!d.is_encrypted());
    assert_eq!(
        d.metadata().expect("metadata").encryption.as_deref(),
        Some("Standard V1 R2 40-bit RC4")
    );
}

#[test]
fn with_password_constructor() {
    let d = Document::from_bytes_with_password(fixture("aes256.pdf"), "user").expect("open");
    assert!(!d.is_encrypted());
    let d = Document::from_bytes_with_password(fixture("aes256.pdf"), "nope").expect("open");
    assert!(d.is_encrypted());
}

fn many_pages(n: usize) -> Vec<u8> {
    let kids: String = (0..n).map(|i| format!("{} 0 R ", 4 + 2 * i)).collect();
    let mut objs = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {n} >>").into_bytes(),
        support::HELVETICA.as_bytes().to_vec(),
    ];
    for i in 0..n {
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {} 0 R \
                 /Resources << /Font << /F1 3 0 R >> >> >>",
                5 + 2 * i
            )
            .into_bytes(),
        );
        let c = format!(
            "BT /F1 12 Tf 72 700 Td (Page {i} text) Tj 0 -14 Td [(more) -300 (words)] TJ ET"
        );
        objs.push(support::stream(c.as_bytes(), ""));
    }
    support::assemble(&objs)
}

fn all_text<E: Executor>(d: &Document, e: &E) -> Vec<String> {
    let opts = ExtractOptions::for_mode(Mode::Text);
    e.map_pages(d.page_count(), |i| {
        leafmark::stext::text(&d.extract_page(i, &opts).expect("page").text, false, false)
    })
}

#[test]
fn sequential_pages_in_order() {
    let d = support::open(many_pages(12));
    let t = all_text(&d, &Sequential);
    assert_eq!(t.len(), 12);
    assert_eq!(t[7], "Page 7 text\nmore words\n");
}

#[cfg(feature = "parallel")]
#[test]
fn parallel_output_is_identical() {
    let d = support::open(many_pages(40));
    assert_eq!(
        all_text(&d, &Sequential),
        all_text(&d, &leafmark::exec::Rayon)
    );
    let opts = ExtractOptions::for_mode(Mode::Dict);
    let seq = Sequential.map_pages(d.page_count(), |i| d.extract_page(i, &opts).expect("page"));
    let par = leafmark::exec::Rayon
        .map_pages(d.page_count(), |i| d.extract_page(i, &opts).expect("page"));
    assert_eq!(seq, par);
}

#[test]
fn extract_pages_keeps_the_requested_order_and_reports_each_failure_in_place() {
    let d = support::open(many_pages(10));
    let opts = ExtractOptions::for_mode(Mode::Words);
    let want = [7usize, 2, 99, 2];
    for got in [
        d.extract_pages(&want, &opts, &Sequential),
        d.extract_pages(&want, &opts, &leafmark::exec::Rayon),
    ] {
        assert_eq!(got.len(), want.len());
        for (r, &i) in got.iter().zip(&want) {
            match d.extract_page(i, &opts) {
                Ok(p) => assert_eq!(r.as_ref().expect("page"), &p),
                Err(_) => assert!(matches!(r, Err(Error::PageOutOfRange { index: 99, .. }))),
            }
        }
    }
}
