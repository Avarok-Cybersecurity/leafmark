//! `leafmark-dump`: prints `text`/`words`/`blocks`/`dict` for a PDF, or times extraction.
//!
//! Usage: `leafmark-dump FILE [--mode text|words|blocks|dict|rawdict|meta|toc|md|chunks|columns] [--pages 0,1]
//! [--flags N] [--bench N] [--threads 1|all]`

mod md;

use std::sync::Arc;
use std::time::Instant;

use leafmark::exec::{Executor, Sequential};
use leafmark::stext::{self, json};
use leafmark::{Document, ExtractOptions, Mode};

struct Args {
    file: String,
    mode: String,
    pages: Option<Vec<usize>>,
    flags: Option<u32>,
    bench: usize,
    parallel: bool,
}

fn parse() -> Result<Args, String> {
    let mut a = Args {
        file: String::new(),
        mode: "text".into(),
        pages: None,
        flags: None,
        bench: 0,
        parallel: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        let mut val = || it.next().ok_or(format!("{x} needs a value"));
        match x.as_str() {
            "--mode" => a.mode = val()?,
            "--pages" => {
                a.pages = Some(
                    val()?
                        .split(',')
                        .map(|p| p.parse().map_err(|_| "bad page"))
                        .collect::<Result<_, _>>()?,
                )
            }
            "--flags" => a.flags = Some(val()?.parse().map_err(|_| "bad flags")?),
            "--bench" => a.bench = val()?.parse().map_err(|_| "bad count")?,
            "--threads" => a.parallel = val()? != "1",
            _ if a.file.is_empty() => a.file = x,
            _ => return Err(format!("unexpected {x}")),
        }
    }
    if a.file.is_empty() {
        return Err("usage: leafmark-dump FILE [--mode M] [--pages P] [--flags N] [--bench N] [--threads 1|all]".into());
    }
    Ok(a)
}

fn mode_of(m: &str) -> Mode {
    match m {
        "words" => Mode::Words,
        "blocks" => Mode::Blocks,
        "dict" => Mode::Dict,
        "rawdict" => Mode::RawDict,
        _ => Mode::Text,
    }
}

fn render(doc: &Document, i: usize, a: &Args, opts: &ExtractOptions) -> String {
    let page = match doc.extract_page(i, opts) {
        Ok(p) => p,
        Err(e) => return format!("<error page {i}: {e}>"),
    };
    for w in &page.warnings {
        eprintln!("page {i}: {w}");
    }
    let mut out = String::new();
    match a.mode.as_str() {
        "words" => json::write_words(&stext::words(&page.text, "", false), &mut out),
        "blocks" => json::write_blocks(&stext::blocks(&page.text, false, false), &mut out),
        "dict" => json::write_dict(&page.text, false, &mut out),
        "rawdict" => json::write_dict(&page.text, true, &mut out),
        "textlist" => json::write_str(&stext::text(&page.text, false, false), &mut out),
        _ => {
            out = stext::text(
                &page.text,
                opts.has(leafmark::flags::TEXT_DEHYPHENATE),
                false,
            )
        }
    }
    out
}

fn main() -> Result<(), String> {
    let a = parse()?;
    let bytes: Arc<[u8]> = std::fs::read(&a.file)
        .map_err(|e| format!("{}: {e}", a.file))?
        .into();
    let t0 = Instant::now();
    let doc = Document::from_bytes(bytes.clone()).map_err(|e| e.to_string())?;
    let open = t0.elapsed();
    match a.mode.as_str() {
        "meta" => {
            println!("{:?}", doc.metadata());
            return Ok(());
        }
        "md" | "chunks" | "columns" => {
            let run = md::MdRun {
                bytes: &bytes,
                chunks: a.mode == "chunks",
                pages: a.pages.as_deref(),
                bench: a.bench,
                parallel: a.parallel,
            };
            return if a.mode == "columns" {
                md::columns(&run)
            } else {
                md::run(&run)
            };
        }
        "toc" => {
            for e in doc.toc().map_err(|e| e.to_string())? {
                println!("[{}, {:?}, {}]", e.level, e.title, e.page);
            }
            return Ok(());
        }
        _ => {}
    }
    let mut opts = ExtractOptions::for_mode(mode_of(&a.mode));
    if let Some(f) = a.flags {
        opts.flags = f;
    }
    let pages: Vec<usize> = a
        .pages
        .clone()
        .unwrap_or_else(|| (0..doc.page_count()).collect());
    if a.bench > 0 {
        let mut best = f64::MAX;
        for _ in 0..a.bench {
            // Cold each round, like the reference's open-and-extract: open and font cache count.
            let t = Instant::now();
            let doc = Document::from_bytes(bytes.clone()).map_err(|e| e.to_string())?;
            let run = |k: usize| render(&doc, pages[k], &a, &opts).len();
            let total: usize = if a.parallel {
                #[cfg(feature = "parallel")]
                {
                    leafmark::exec::Rayon
                        .map_pages(pages.len(), run)
                        .iter()
                        .sum()
                }
                #[cfg(not(feature = "parallel"))]
                {
                    Sequential.map_pages(pages.len(), run).iter().sum()
                }
            } else {
                Sequential.map_pages(pages.len(), run).iter().sum()
            };
            std::hint::black_box(total);
            best = best.min(t.elapsed().as_secs_f64());
        }
        eprintln!(
            "{}: open {:.2} ms, {} pages, best {:.1} ms total incl. open, {:.3} ms/page ({})",
            a.file,
            open.as_secs_f64() * 1e3,
            pages.len(),
            best * 1e3,
            best * 1e3 / pages.len().max(1) as f64,
            if a.parallel { "parallel" } else { "1 thread" }
        );
        return Ok(());
    }
    let json = a.mode != "text";
    if json {
        print!("[");
    }
    for (k, &i) in pages.iter().enumerate() {
        if json && k > 0 {
            println!(",");
        }
        print!("{}", render(&doc, i, &a, &opts));
    }
    if json {
        println!("]");
    }
    Ok(())
}
