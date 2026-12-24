//! `--mode md` (one Markdown string) and `--mode chunks` (a JSON array of per-page texts),
//! through `leafmark::convert` with the classic defaults; `--bench N` times either.

use std::sync::Arc;
use std::time::Instant;

use leafmark::convert;
use leafmark::exec::{Executor, Sequential};
use leafmark::markdown::{Options, PageSelection};
use leafmark::Document;

use leafmark::stext::json;

/// What to produce, and how.
pub struct MdRun<'a> {
    pub bytes: &'a Arc<[u8]>,
    pub chunks: bool,
    pub pages: Option<&'a [usize]>,
    pub bench: usize,
    pub parallel: bool,
}

fn options(pages: Option<&[usize]>) -> Options {
    let mut o = Options::default();
    if let Some(p) = pages {
        o.pages = PageSelection::List(p.iter().map(|&i| i as i64).collect());
    }
    o
}

fn produce<E: Executor>(
    doc: &Document,
    o: &Options,
    chunks: bool,
    exec: &E,
) -> Result<String, String> {
    if !chunks {
        return convert::to_markdown(doc, o, exec).map_err(|e| e.to_string());
    }
    let pages = convert::to_page_chunks(doc, o, exec).map_err(|e| e.to_string())?;
    let mut out = String::from("[");
    for (k, p) in pages.iter().enumerate() {
        if k > 0 {
            out.push_str(",\n");
        }
        json::write_str(&p.text, &mut out);
    }
    out.push_str("]\n");
    Ok(out)
}

fn run_once(r: &MdRun<'_>, o: &Options) -> Result<String, String> {
    let doc = Document::from_bytes(r.bytes.clone()).map_err(|e| e.to_string())?;
    if r.parallel {
        #[cfg(feature = "parallel")]
        return produce(&doc, o, r.chunks, &leafmark::exec::Rayon);
    }
    produce(&doc, o, r.chunks, &Sequential)
}

/// `--mode columns`: the column boxes of each selected page as JSON.
pub fn columns(r: &MdRun<'_>) -> Result<(), String> {
    let doc = Document::from_bytes(r.bytes.clone()).map_err(|e| e.to_string())?;
    let all: Vec<usize> = (0..doc.page_count()).collect();
    let mut out = String::from("[");
    for (k, &i) in r.pages.unwrap_or(&all).iter().enumerate() {
        let boxes =
            convert::column_boxes(&doc, i, &Options::default()).map_err(|e| e.to_string())?;
        out.push_str(if k > 0 { ",\n[" } else { "[" });
        let rects: Vec<String> = boxes
            .iter()
            .map(|b| format!("[{},{},{},{}]", b.x0, b.y0, b.x1, b.y1))
            .collect();
        out.push_str(&rects.join(","));
        out.push(']');
    }
    println!("{out}]");
    Ok(())
}

/// Print the output, or with `bench > 0` the best cold wall time (open included) to stderr.
pub fn run(r: &MdRun<'_>) -> Result<(), String> {
    let o = options(r.pages);
    if r.bench == 0 {
        print!("{}", run_once(r, &o)?);
        return Ok(());
    }
    let mut best = f64::MAX;
    let mut n_pages = 0;
    for _ in 0..r.bench {
        let t = Instant::now();
        let out = run_once(r, &o)?;
        best = best.min(t.elapsed().as_secs_f64());
        std::hint::black_box(out);
        n_pages = Document::from_bytes(r.bytes.clone())
            .map_err(|e| e.to_string())?
            .page_count();
    }
    let n = r.pages.map_or(n_pages, <[usize]>::len);
    eprintln!(
        "markdown: {} pages, best {:.1} ms total incl. open, {:.3} ms/page ({})",
        n,
        best * 1e3,
        best * 1e3 / n.max(1) as f64,
        if r.parallel { "parallel" } else { "1 thread" }
    );
    Ok(())
}
