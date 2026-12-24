//! The README's Rust quick start, in the shape it is printed: `?` into `Box<dyn Error>`.
#![cfg(feature = "std")]

mod support;

use std::sync::Arc;

use leafmark::{convert, exec::Sequential, markdown::Options, Document};

fn quick_start(bytes: Arc<[u8]>) -> Result<String, Box<dyn std::error::Error>> {
    let doc = Document::from_bytes(bytes)?;
    let md = convert::to_markdown(&doc, &Options::default(), &Sequential)?;
    Ok(md)
}

#[test]
fn the_readme_quick_start_compiles_and_converts() {
    let page = support::Page::new("BT /F1 11 Tf 72 720 Td (hello from the readme) Tj ET\n");
    let md = quick_start(page.bytes().into()).unwrap();
    assert!(md.contains("hello from the readme"), "{md}");
}

#[test]
fn a_conversion_error_keeps_its_cause() {
    let Err(cause) = Document::from_bytes(Arc::from(&b"not a pdf"[..])) else {
        panic!("not a pdf opened");
    };
    let err = convert::ConvertError::from(cause.clone());
    let source = std::error::Error::source(&err).expect("a source");
    assert_eq!(source.to_string(), cause.to_string());
}
