//! `leafmark`: PDF → Markdown on the command line. See `args::USAGE`.

mod args;
#[path = "../leafmark-dump/json.rs"]
#[allow(dead_code)] // shared with leafmark-dump; this binary uses only `esc`
mod json;

use std::fmt::Write as _;
use std::io::Write as _;
use std::process::ExitCode;
use std::sync::Arc;

use leafmark::convert::{self, ConvertError};
use leafmark::exec::{Executor, Sequential};
use leafmark::markdown::{Options, PageChunk, PageSelection};
use leafmark::pool::Pool;
use leafmark::Document;

use args::{Command, Convert};

fn run_with<E: Executor>(
    doc: &Document,
    o: &Options,
    chunks: bool,
    exec: &E,
) -> Result<String, ConvertError> {
    if !chunks {
        return convert::to_markdown(doc, o, exec);
    }
    let mut out = String::new();
    for c in convert::to_page_chunks(doc, o, exec)? {
        chunk_json(&c, &mut out);
        out.push('\n');
    }
    Ok(out)
}

fn nums(v: &[f32], out: &mut String) {
    out.push('[');
    for (i, x) in v.iter().enumerate() {
        let sep = if i > 0 { "," } else { "" };
        let x = if x.is_finite() { *x } else { 0.0 };
        write!(out, "{sep}{x}").expect("writing to a String");
    }
    out.push(']');
}

/// pymupdf4llm's `page_chunks` keys; `metadata` carries only the 1-based `page`.
fn chunk_json(c: &PageChunk, out: &mut String) {
    write!(
        out,
        "{{\"metadata\":{{\"page\":{}}},\"toc_items\":[",
        c.page
    )
    .expect("String");
    for (i, t) in c.toc_items.iter().enumerate() {
        write!(out, "{}[{},", if i > 0 { "," } else { "" }, t.level).expect("String");
        json::esc(&t.title, out);
        write!(out, ",{}]", t.page).expect("String");
    }
    out.push_str("],\"tables\":[");
    for (i, t) in c.tables.iter().enumerate() {
        out.push_str(if i > 0 { ",{\"bbox\":" } else { "{\"bbox\":" });
        nums(&[t.bbox.x0, t.bbox.y0, t.bbox.x1, t.bbox.y1], out);
        write!(out, ",\"rows\":{},\"columns\":{}}}", t.rows, t.columns).expect("String");
    }
    out.push_str("],\"images\":[");
    for (i, m) in c.images.iter().enumerate() {
        write!(
            out,
            "{}{{\"number\":{i},\"bbox\":",
            if i > 0 { "," } else { "" }
        )
        .expect("String");
        nums(&[m.bbox.x0, m.bbox.y0, m.bbox.x1, m.bbox.y1], out);
        write!(out, ",\"width\":{},\"height\":{}}}", m.width, m.height).expect("String");
    }
    out.push_str("],\"graphics\":[");
    for (i, r) in c.graphics.iter().enumerate() {
        out.push_str(if i > 0 { "," } else { "" });
        nums(&[r.x0, r.y0, r.x1, r.y1], out);
    }
    out.push_str("],\"text\":");
    json::esc(&c.text, out);
    out.push_str(",\"words\":[]}");
}

fn convert(c: &Convert) -> Result<(), String> {
    let bytes: Arc<[u8]> = std::fs::read(&c.input)
        .map_err(|e| format!("{}: {e}", c.input))?
        .into();
    let doc = Document::from_bytes(bytes).map_err(|e| format!("{}: {e}", c.input))?;
    let mut o = Options::default();
    if let Some(spec) = &c.pages {
        let list = args::pages(spec, doc.page_count())?;
        o.pages = PageSelection::List(list.into_iter().map(|p| p as i64).collect());
    }
    let threads = match c.threads {
        Some(n) => n,
        None => std::thread::available_parallelism().map_or(1, |n| n.get()),
    };
    let text = if threads == 1 {
        run_with(&doc, &o, c.page_chunks, &Sequential)
    } else {
        run_with(&doc, &o, c.page_chunks, &Pool::new(threads)?)
    }
    .map_err(|e| format!("{}: {e}", c.input))?;
    match &c.output {
        Some(path) => std::fs::write(path, text).map_err(|e| format!("{path}: {e}")),
        None => std::io::stdout()
            .lock()
            .write_all(text.as_bytes())
            .map_err(|e| format!("standard output: {e}")),
    }
}

fn main() -> ExitCode {
    let result = match args::parse(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            println!("{}", args::USAGE);
            Ok(())
        }
        Ok(Command::Version) => {
            println!("leafmark {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Ok(Command::Convert(c)) => convert(&c),
        Err(e) => Err(format!("{e}\n\n{}", args::USAGE)),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("leafmark: {e}");
            ExitCode::FAILURE
        }
    }
}
