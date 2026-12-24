//! Which rulings make a table: measured against the reference with generated pages.
mod page_builder;

use leafmark::markdown::Options;
use page_builder::*;

const XS: [f32; 4] = [100.0, 200.0, 300.0, 400.0];
const YS: [f32; 4] = [100.0, 120.0, 140.0, 160.0];

fn page(rules: Vec<leafmark::vector::Drawing>, texts: &[(usize, usize)]) -> String {
    let mut b = PageBuilder::new(612.0, 792.0);
    for &(r, c) in texts {
        b.block()
            .text(XS[c] + 5.0, YS[r + 1] - 6.0, &format!("r{r}c{c}"), 11.0);
    }
    b.block().text(72.0, 300.0, "body text", 11.0);
    let mut p = PageData::new(b.finish());
    p.drawings = rules;
    md_with(&[p], &Options::default())
}

fn all_cells(rows: usize, cols: usize) -> Vec<(usize, usize)> {
    (0..rows)
        .flat_map(|r| (0..cols).map(move |c| (r, c)))
        .collect()
}

fn horizontals(ys: &[f32]) -> Vec<leafmark::vector::Drawing> {
    ys.iter()
        .map(|&y| stroke_line(XS[0], y, XS[3], y))
        .collect()
}

#[test]
fn interior_rules_get_the_outer_sides() {
    let mut rules = horizontals(&YS);
    rules.extend([200.0, 300.0].map(|x| stroke_line(x, YS[0], x, YS[3])));
    let out = page(rules, &all_cells(3, 3));
    assert!(
        out.starts_with("|r0c0|r0c1|r0c2|\n|---|---|---|\n|r1c0|r1c1|r1c2|\n"),
        "{out:?}"
    );
    // Negative control: horizontals alone cross nothing, so there is no table.
    let out = page(horizontals(&YS), &all_cells(3, 3));
    assert!(!out.contains('|'), "{out:?}");
}

#[test]
fn one_row_or_one_column_is_no_table() {
    let out = page(grid(&XS, &YS[..2]), &all_cells(1, 3));
    assert!(!out.contains('|'), "{out:?}");
    let out = page(grid(&XS[..2], &YS), &all_cells(3, 1));
    assert!(!out.contains('|'), "{out:?}");
    // Control: two by two is a table.
    let out = page(grid(&XS[..3], &YS[..3]), &all_cells(2, 2));
    assert!(
        out.starts_with("|r0c0|r0c1|\n|---|---|\n|r1c0|r1c1|\n"),
        "{out:?}"
    );
}

#[test]
fn a_grid_without_text_is_no_table() {
    let out = page(grid(&XS[..3], &YS[..3]), &[]);
    assert!(!out.contains('|'), "{out:?}");
    // Control: one cell of text makes it a table, the empty header named.
    let out = page(grid(&XS[..3], &YS[..3]), &[(1, 1)]);
    assert!(
        out.starts_with("|Col1|Col2|\n|---|---|\n||r1c1|\n"),
        "{out:?}"
    );
}
