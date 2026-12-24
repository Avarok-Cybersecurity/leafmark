//! Opens arbitrary bytes and extracts every page in every mode: must never panic.
#![no_main]

use std::sync::Arc;

use leafmark::{Document, ExtractOptions, Mode};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(mut doc) = Document::from_bytes(Arc::from(data)) else { return };
    let _ = doc.authenticate("");
    let _ = doc.metadata();
    let _ = doc.toc();
    for i in 0..doc.page_count().min(8) {
        for mode in [Mode::Text, Mode::Dict] {
            if let Ok(p) = doc.extract_page(i, &ExtractOptions::for_mode(mode)) {
                let _ = leafmark::stext::text(&p.text, true, true);
                let _ = leafmark::stext::words(&p.text, "", true);
                let _ = leafmark::stext::blocks(&p.text, false, true);
            }
        }
    }
});
