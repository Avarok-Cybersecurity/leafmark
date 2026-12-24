//! The `leafmark` binary end to end (built with the `cli` feature).
#![cfg(feature = "cli")]

mod support;

use std::path::PathBuf;
use std::process::{Command, Output};

/// `n` pages, page `i` (0-based) saying `Page <i+1> body`.
fn pages_pdf(n: usize) -> Vec<u8> {
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    let mut objs = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes(),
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
        let content = format!("BT /F1 11 Tf 72 720 Td (Page {} body) Tj ET", i + 1);
        objs.push(support::stream(content.as_bytes(), ""));
    }
    support::assemble(&objs)
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn leafmark(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_leafmark"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(o: &Output) -> String {
    assert!(
        o.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn input(name: &str, pages: usize) -> String {
    let path = scratch(name);
    std::fs::write(&path, pages_pdf(pages)).unwrap();
    path.to_str().unwrap().to_owned()
}

#[test]
fn converts_every_page_to_standard_output() {
    let pdf = input("all.pdf", 3);
    let md = stdout(&leafmark(&[&pdf]));
    let order: Vec<usize> = (1..=3)
        .map(|i| md.find(&format!("Page {i} body")).unwrap())
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{md}");
    assert_eq!(md, stdout(&leafmark(&[&pdf, "--threads", "1"])));
    assert_eq!(md, stdout(&leafmark(&[&pdf, "--threads", "3"])));
}

#[test]
fn page_spec_selects_one_based_pages_in_the_order_given() {
    let pdf = input("spec.pdf", 5);
    let md = stdout(&leafmark(&[&pdf, "--pages", "4-N,1"]));
    let found: Vec<usize> = (1..=5)
        .filter(|i| md.contains(&format!("Page {i} body")))
        .collect();
    assert_eq!(found, [1, 4, 5]);
    assert!(md.find("Page 5 body").unwrap() < md.find("Page 1 body").unwrap());
}

#[test]
fn writes_the_output_file() {
    let pdf = input("out.pdf", 2);
    let out = scratch("out.md");
    let o = leafmark(&[&pdf, "-o", out.to_str().unwrap(), "--pages", "2"]);
    assert_eq!(stdout(&o), "");
    let md = std::fs::read_to_string(&out).unwrap();
    assert!(
        md.contains("Page 2 body") && !md.contains("Page 1 body"),
        "{md}"
    );
}

#[test]
fn page_chunks_print_one_json_object_per_line() {
    let pdf = input("chunks.pdf", 3);
    let text = stdout(&leafmark(&[&pdf, "--page-chunks", "--pages", "3,1"]));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("{\"metadata\":{\"page\":3},\"toc_items\":[],\"tables\":[]"));
    assert!(lines[0].contains("Page 3 body") && lines[1].contains("\"page\":1"));
    assert!(lines[1].ends_with(",\"words\":[]}"));
}

#[test]
fn failures_exit_nonzero_with_a_message() {
    let pdf = input("bad.pdf", 2);
    for (args, message) in [
        (
            vec![pdf.as_str(), "--pages", "3"],
            "page 3 not in document (1-2)",
        ),
        (
            vec![pdf.as_str(), "--threads", "0"],
            "--threads must be at least 1",
        ),
        (vec!["/nonexistent/x.pdf"], "/nonexistent/x.pdf: "),
        (vec![], "no input file"),
    ] {
        let o = leafmark(&args);
        assert!(!o.status.success());
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(
            err.starts_with("leafmark: ") && err.contains(message),
            "{err}"
        );
    }
    let not_pdf = scratch("not.pdf");
    std::fs::write(&not_pdf, b"hello").unwrap();
    let o = leafmark(&[not_pdf.to_str().unwrap()]);
    assert!(String::from_utf8_lossy(&o.stderr).contains("Failed to open stream"));
}

#[test]
fn help_and_version() {
    assert!(stdout(&leafmark(&["--help"])).starts_with("usage: leafmark INPUT.pdf"));
    let v = stdout(&leafmark(&["-V"]));
    assert_eq!(v.trim(), format!("leafmark {}", env!("CARGO_PKG_VERSION")));
}
