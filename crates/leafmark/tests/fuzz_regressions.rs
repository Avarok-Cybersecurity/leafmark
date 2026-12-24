//! Inputs the fuzzers found, kept so they keep passing: each must open and extract without
//! panicking.

use std::sync::Arc;

use leafmark::{Document, ExtractOptions, Mode};

fn survives(name: &str) {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/fuzz")
        .join(name);
    let Ok(mut doc) = Document::from_bytes(Arc::from(std::fs::read(p).expect("fixture"))) else {
        return;
    };
    let _ = doc.authenticate("");
    for i in 0..doc.page_count().min(8) {
        for mode in [Mode::Text, Mode::Dict] {
            let _ = doc.extract_page(i, &ExtractOptions::for_mode(mode));
        }
    }
}

/// A `Kids` array holding `3 0 0 obj`: hayro-syntax 0.8 validated it, then panicked reading it
/// back; 0.10 reads it as an error.
#[test]
fn array_item_unreadable_in_context() {
    survives("array-item-unreadable-in-context.pdf");
}
