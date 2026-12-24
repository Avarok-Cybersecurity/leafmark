//! Spec 02 A6 (tables).
mod page_builder;

use leafmark::geom::Rect;
use leafmark::markdown::{
    to_page_chunks, DocumentInput, Options, PageInput, Sequential, TableOutput, TableStrategy,
};
use page_builder::*;

const XS: [f32; 4] = [72.0, 192.0, 312.0, 432.0];
const YS: [f32; 5] = [80.0, 100.0, 120.0, 140.0, 160.0];

fn cells(b: &mut PageBuilder, rows: &[[&str; 3]]) {
    for (r, row) in rows.iter().enumerate() {
        b.block();
        for (c, t) in row.iter().enumerate() {
            if !t.is_empty() {
                b.text(XS[c] + 3.0, YS[r] + 14.0, t, 11.0);
            }
        }
    }
}

fn simple() -> PageData {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 70.0, "Table below:", 11.0);
    cells(
        &mut b,
        &[
            ["Name", "Qty", "Price"],
            ["Apple", "3", "1.20"],
            ["Pear|x", "10", "0.50"],
            ["Long name here", "", "9.99"],
        ],
    );
    b.block().text(72.0, 180.0, "Text after table.", 11.0);
    let mut p = PageData::new(b.finish());
    p.drawings = grid(&XS, &YS);
    p
}

#[test]
fn a6_2_a6_3_a6_6_a6_7_a6_8_pipe_table_in_reading_order() {
    assert_eq!(
        md_with(&[simple()], &Options::default()),
        "Table below:\n\n|Name|Qty|Price|\n|---|---|---|\n|Apple|3|1.20|\n|Pear|x|10|0.50|\n|Long name here||9.99|\n\n\n\nText after table.\n\n\n"
    );
}

#[test]
fn a6_1_aligned_text_without_rules_is_not_a_table() {
    let mut p = simple();
    p.drawings.clear();
    let out = md_with(&[p], &Options::default());
    assert!(
        out.contains("Name Qty Price\n\nApple 3 1.20\n\n"),
        "{out:?}"
    );
    assert!(!out.contains('|') || out.contains("Pear|x 10"), "{out:?}");
}

#[test]
fn a6_11_disabled_tables_leave_the_text() {
    for o in [
        Options {
            table_strategy: TableStrategy::Disabled,
            ..Options::default()
        },
        Options {
            ignore_graphics: true,
            ..Options::default()
        },
        Options {
            graphics_limit: Some(3),
            ..Options::default()
        },
    ] {
        let out = md_with(&[simple()], &o);
        assert!(!out.contains("|---|"), "{out:?}");
        // A6.11: text sitting on a rule may come out underlined (the rule 6 pt below the
        // baseline is within twice the descender).
        let plain = out.replace("<u>", "").replace("</u>", "");
        assert!(plain.contains("Apple 3 1.20"), "{out:?}");
    }
}

fn merged() -> PageData {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 76.0, "Merged cell table:", 11.0);
    b.block()
        .text(75.0, 94.0, "Key", 11.0)
        .text(195.0, 94.0, "Span Header", 11.0);
    b.block()
        .text(75.0, 114.0, "k1", 11.0)
        .text(195.0, 114.0, "a", 11.0)
        .text(315.0, 114.0, "b", 11.0);
    b.block().text(75.0, 134.0, "two", 11.0);
    let mut p = PageData::new(b.finish());
    let ys = [80.0, 100.0, 120.0, 140.0];
    p.drawings = ys.iter().map(|&y| stroke_line(72.0, y, 432.0, y)).collect();
    p.drawings.extend(
        [72.0, 192.0, 432.0]
            .iter()
            .map(|&x| stroke_line(x, 80.0, x, 140.0)),
    );
    p.drawings.push(stroke_line(312.0, 100.0, 312.0, 140.0));
    p
}

#[test]
fn a6_4_a6_5_external_header_and_repeated_spanning_cells() {
    let out = md_with(&[merged()], &Options::default());
    assert!(
        out.starts_with("|Merged cell table:|Col2|Col3|\n|---|---|---|\n|Key|Span Header|Span Header|\n|k1|a|b|\n|two|||\n"),
        "{out:?}"
    );
    assert!(
        !out.contains("Merged cell table:\n"),
        "the header line is not repeated: {out:?}"
    );
}

#[test]
fn a6_9_html_output() {
    let o = Options {
        table_output: TableOutput::Html,
        ..Options::default()
    };
    let out = md_with(&[merged()], &o);
    assert!(
        out.starts_with(
            "<table><tr><th>Key</th><th colspan=\"2\">Span Header</th></tr><tr><th>k1</th><th>a</th><th>b</th></tr><tr><td>two</td><td></td><td></td></tr></table>\n"
        ),
        "{out:?}"
    );
}

#[test]
fn a6_6_multi_line_cells_join_with_br() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(75.0, 94.0, "head", 11.0)
        .text(195.0, 94.0, "other", 11.0);
    b.block()
        .text(75.0, 114.0, "train", 11.0)
        .text(75.0, 128.0, "steps", 11.0)
        .text(195.0, 114.0, "x", 11.0);
    let mut p = PageData::new(b.finish());
    p.drawings = grid(&[72.0, 192.0, 312.0], &[80.0, 100.0, 140.0]);
    let out = md_with(&[p], &Options::default());
    assert!(
        out.starts_with("|head|other|\n|---|---|\n|train<br>steps|x|\n"),
        "{out:?}"
    );
}

fn filled_grid() -> PageData {
    let mut p = simple();
    p.drawings = (0..4)
        .flat_map(|r| (0..3).map(move |c| (r, c)))
        .map(|(r, c)| {
            fill_rect(
                Rect::new(XS[c] + 1.0, YS[r] + 1.0, XS[c + 1] - 1.0, YS[r + 1] - 1.0),
                0xdddddd,
            )
        })
        .collect();
    p
}

#[test]
fn lines_strict_ignores_fill_only_backgrounds_but_lines_uses_them() {
    let strict = md_with(&[filled_grid()], &Options::default());
    assert!(!strict.contains("|---|"), "{strict:?}");
    let o = Options {
        table_strategy: TableStrategy::Lines,
        ..Options::default()
    };
    let lines = md_with(&[filled_grid()], &o);
    assert!(
        lines.contains("|Name|Qty|Price|\n|---|---|---|\n|Apple|3|1.20|"),
        "{lines:?}"
    );
}

#[test]
fn a6_10_page_chunk_table_records() {
    let p = simple();
    let inputs = [PageInput {
        number: 0,
        rotation: 0,
        text: &p.text,
        drawings: &p.drawings,
        links: &[],
        images: &[],
    }];
    let chunks = to_page_chunks(
        &DocumentInput {
            pages: &inputs,
            toc: &[],
        },
        &Options::default(),
        &Sequential,
    )
    .unwrap();
    assert_eq!(chunks.len(), 1);
    let t = &chunks[0].tables;
    assert_eq!(t.len(), 1);
    assert_eq!(
        (t[0].bbox, t[0].rows, t[0].columns),
        (Rect::new(72.0, 80.0, 432.0, 160.0), 4, 3)
    );
    assert_eq!(chunks[0].page, 1);
}
