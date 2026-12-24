//! `authenticate` codes for every standard-handler revision (measured): 2 for the user
//! password, 4 for the owner password, 6 when one password is both, 0 otherwise.

use std::sync::Arc;

use leafmark::{Document, ExtractOptions, Mode};

fn open(name: &str) -> Document {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/enc")
        .join(name);
    Document::from_bytes(Arc::from(std::fs::read(p).expect("fixture"))).expect("open")
}

const KINDS: [(&str, &str); 4] = [
    ("rc4-40", "Standard V1 R2 40-bit RC4"),
    ("rc4-128", "Standard V2 R3 128-bit RC4"),
    ("aes-128", "Standard V4 R4 128-bit AES"),
    ("aes-256", "Standard V5 R6 256-bit AES"),
];

fn code(name: &str, pw: &str) -> i32 {
    let mut d = open(name);
    let c = d.authenticate(pw);
    if c != 0 {
        let page = d
            .extract_page(0, &ExtractOptions::for_mode(Mode::Text))
            .expect("page");
        assert_eq!(
            leafmark::stext::text(&page.text, false, false),
            "Secret text\n"
        );
    }
    c
}

#[test]
fn distinct_user_and_owner_passwords() {
    for (k, describe) in KINDS {
        let name = format!("{k}-distinct.pdf");
        let got: Vec<i32> = ["", "user", "owner", "bad"]
            .iter()
            .map(|pw| code(&name, pw))
            .collect();
        assert_eq!(got, [0, 2, 4, 0], "{k}");
        let mut d = open(&name);
        d.authenticate("owner");
        assert_eq!(
            d.metadata().expect("meta").encryption.as_deref(),
            Some(describe)
        );
    }
}

#[test]
fn one_password_for_both() {
    for (k, _) in KINDS {
        let name = format!("{k}-same.pdf");
        assert_eq!((code(&name, "same"), code(&name, "user")), (6, 0), "{k}");
    }
}
