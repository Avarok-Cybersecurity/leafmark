//! Calibration harness (ignored): renders pages read from a TSV page dump (written by
//! `scripts/dict-to-tsv.py` from the reference's `get_text("dict")`) so the Markdown layer can be
//! diffed against the reference Markdown outside the repository. Inputs come from the
//! environment; nothing is committed.
//! `LEAFMARK_CALIB_TSV=… LEAFMARK_CALIB_OUT=… [LEAFMARK_CALIB_PAGES=0,1] cargo test --test
//! md_calibrate -- --ignored`
mod page_builder;

use std::sync::Arc;

use leafmark::geom::{Point, Rect};
use leafmark::markdown::{Options, PageSelection};
use leafmark::stext::model::{Block, BlockKind, Char, Line, Span, TextPage};
use page_builder::*;

fn f(v: &[&str], i: usize) -> f32 {
    v[i].parse().expect("number")
}

fn parse(tsv: &str) -> Vec<TextPage> {
    let mut pages: Vec<TextPage> = Vec::new();
    for row in tsv.lines() {
        let mut cols = row.split('\t');
        let head = cols.next().unwrap_or("");
        let text = cols.next().unwrap_or("");
        let font = cols.next().unwrap_or("");
        let v: Vec<&str> = head.split(' ').collect();
        match v[0] {
            "P" => pages.push(TextPage {
                width: f(&v, 1),
                height: f(&v, 2),
                ..TextPage::default()
            }),
            "B" => {
                let p = pages.last_mut().expect("page");
                let n = p.lines.len() as u32;
                let number = p.blocks.len() as u32;
                p.blocks.push(Block {
                    number,
                    bbox: Rect::default(),
                    kind: BlockKind::Text(n..n),
                });
            }
            "L" => {
                let p = pages.last_mut().expect("page");
                let n = p.spans.len() as u32;
                let dir = Point {
                    x: f(&v, 2),
                    y: f(&v, 3),
                };
                p.lines.push(Line {
                    spans: n..n,
                    wmode: v[1].parse().expect("wmode"),
                    dir,
                    bbox: Rect::default(),
                });
                if let Some(Block {
                    kind: BlockKind::Text(r),
                    ..
                }) = p.blocks.last_mut()
                {
                    r.end += 1;
                }
            }
            "S" => {
                let p = pages.last_mut().expect("page");
                let bbox = Rect::new(f(&v, 10), f(&v, 11), f(&v, 12), f(&v, 13));
                let n = text.chars().count().max(1) as f32;
                let w = bbox.width() / n;
                let start = p.chars.len() as u32;
                for (k, c) in text.chars().enumerate() {
                    let x = bbox.x0 + w * k as f32;
                    let cb = Rect::new(x, bbox.y0, x + w, bbox.y1);
                    p.chars.push(Char {
                        c,
                        origin: Point { x, y: f(&v, 9) },
                        bbox: cb,
                        synthetic: false,
                    });
                }
                let end = p.chars.len() as u32;
                p.spans.push(Span {
                    size: f(&v, 1),
                    flags: v[2].parse().expect("flags"),
                    char_flags: v[3].parse().expect("char_flags"),
                    bidi: 0,
                    font: Arc::from(font),
                    color: v[4].parse().expect("color"),
                    alpha: v[5].parse().expect("alpha"),
                    ascender: f(&v, 6),
                    descender: f(&v, 7),
                    origin: Point {
                        x: f(&v, 8),
                        y: f(&v, 9),
                    },
                    bbox,
                    chars: start..end,
                });
                let l = p.lines.last_mut().expect("line");
                l.spans.end += 1;
                l.bbox = if l.spans.len() == 1 {
                    bbox
                } else {
                    l.bbox.union(&bbox)
                };
            }
            _ => panic!("bad row {row}"),
        }
    }
    for p in &mut pages {
        for b in &mut p.blocks {
            if let BlockKind::Text(r) = &b.kind {
                b.bbox = p.lines[r.start as usize..r.end as usize]
                    .iter()
                    .fold(p.lines[r.start as usize].bbox, |a, l| a.union(&l.bbox));
            }
        }
    }
    pages
}

#[test]
#[ignore = "needs reference dumps from the environment"]
fn calibrate() {
    let tsv =
        std::fs::read_to_string(std::env::var("LEAFMARK_CALIB_TSV").expect("LEAFMARK_CALIB_TSV"))
            .expect("read");
    let pages: Vec<PageData> = parse(&tsv).into_iter().map(PageData::new).collect();
    let sel = std::env::var("LEAFMARK_CALIB_PAGES").ok();
    let pages_opt = sel.map_or(PageSelection::All, |s| {
        PageSelection::List(s.split(',').map(|n| n.parse().expect("page")).collect())
    });
    let o = Options {
        pages: pages_opt,
        ..Options::default()
    };
    std::fs::write(
        std::env::var("LEAFMARK_CALIB_OUT").expect("LEAFMARK_CALIB_OUT"),
        md_with(&pages, &o),
    )
    .expect("write");
}
