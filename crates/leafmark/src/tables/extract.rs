//! Cell text (A6.6: lines joined with `<br>`), the cell matrix with spanning cells repeated
//! across columns (A6.5), and the header row (A6.3, A6.4).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{Table, TableGrid, NO_CELL};
use crate::geom::Rect;
use crate::markdown::chars::push_output_char;
use crate::stext::model::{char_flags, TextPage};

/// The header row of a table.
#[derive(Debug, Clone, PartialEq)]
pub struct TableHeader {
    /// One name per column; missing names are `Col1`, `Col2`, … (1-based).
    pub names: Vec<String>,
    /// The header is a text line above the table rather than its first row.
    pub external: bool,
    /// The external header line's box (its text is not repeated in the body).
    pub bbox: Option<Rect>,
}

fn index(v: &[f32], x: f32) -> Option<usize> {
    if x < v[0] || x > v[v.len() - 1] {
        return None;
    }
    Some(
        v.partition_point(|&b| b <= x)
            .saturating_sub(1)
            .min(v.len() - 2),
    )
}

fn cover(g: &TableGrid) -> Vec<u32> {
    let cols = g.col_count();
    let mut cover = vec![NO_CELL; g.row_count() * cols];
    for (i, c) in g.cells.iter().enumerate() {
        for r in c.row..c.row + c.rows {
            for k in c.col..c.col + c.cols {
                cover[r as usize * cols + k as usize] = i as u32;
            }
        }
    }
    cover
}

fn end_segment(buf: &mut String, seg_start: usize) {
    let kept = buf[seg_start..].trim_end_matches(' ').len();
    buf.truncate(seg_start + kept);
    if buf.len() == seg_start && buf.ends_with("<br>") {
        buf.truncate(seg_start - 4);
    }
}

/// Text of every cell, in `g.cells` order.
fn cell_texts(
    page: &TextPage,
    g: &TableGrid,
    cover: &[u32],
    keep: &dyn Fn(u32) -> bool,
    glyphs: bool,
) -> Vec<String> {
    let mut bufs = vec![String::new(); g.cells.len()];
    let mut last_line = vec![u32::MAX; g.cells.len()];
    let mut seg_start = vec![0usize; g.cells.len()];
    let cols = g.col_count();
    for (li, line) in page.lines.iter().enumerate() {
        let li = li as u32;
        for si in line.spans.clone() {
            if !keep(si) {
                continue;
            }
            let s = &page.spans[si as usize];
            let unmapped =
                s.char_flags & (char_flags::UNICODE_IS_CID | char_flags::UNICODE_IS_GID) != 0;
            for ch in &page.chars[s.chars.start as usize..s.chars.end as usize] {
                let (cx, cy) = (
                    (ch.bbox.x0 + ch.bbox.x1) / 2.0,
                    (ch.bbox.y0 + ch.bbox.y1) / 2.0,
                );
                let (Some(c), Some(r)) = (index(&g.xs, cx), index(&g.ys, cy)) else {
                    continue;
                };
                let cell = cover[r * cols + c];
                if cell == NO_CELL {
                    continue;
                }
                let k = cell as usize;
                if last_line[k] != li {
                    if last_line[k] != u32::MAX {
                        end_segment(&mut bufs[k], seg_start[k]);
                        if !bufs[k].is_empty() {
                            bufs[k].push_str("<br>");
                        }
                    }
                    last_line[k] = li;
                    seg_start[k] = bufs[k].len();
                }
                if bufs[k].len() == seg_start[k] && ch.c.is_whitespace() {
                    continue;
                }
                push_output_char(&mut bufs[k], ch.c, unmapped, glyphs);
            }
        }
    }
    for (k, b) in bufs.iter_mut().enumerate() {
        end_segment(b, seg_start[k]);
        if b.ends_with("<br>") {
            b.truncate(b.len() - 4);
        }
    }
    bufs
}

fn col_name(i: usize, s: &str) -> String {
    if s.is_empty() {
        format!("Col{}", i + 1)
    } else {
        String::from(s)
    }
}

/// Open choice (design note): the header lies outside when the first row has a cell spanning
/// several columns and a text line sits directly above the top rule.
fn external_header(
    page: &TextPage,
    g: &TableGrid,
    keep: &dyn Fn(u32) -> bool,
    glyphs: bool,
) -> Option<(Vec<String>, Rect)> {
    if !g.cells.iter().any(|c| c.row == 0 && c.cols > 1) {
        return None;
    }
    let top = g.bbox.y0;
    let line = page
        .lines
        .iter()
        .filter(|l| l.spans.clone().any(keep))
        .filter(|l| l.bbox.y1 <= top + 1.0 && top - l.bbox.y1 <= l.bbox.height())
        .filter(|l| l.bbox.x1 > g.bbox.x0 && l.bbox.x0 < g.bbox.x1)
        .max_by(|a, b| a.bbox.y1.total_cmp(&b.bbox.y1))?;
    let mut names = vec![String::new(); g.col_count()];
    for si in line.spans.clone().filter(|&s| keep(s)) {
        let s = &page.spans[si as usize];
        let unmapped =
            s.char_flags & (char_flags::UNICODE_IS_CID | char_flags::UNICODE_IS_GID) != 0;
        for ch in &page.chars[s.chars.start as usize..s.chars.end as usize] {
            let cx = ((ch.bbox.x0 + ch.bbox.x1) / 2.0).clamp(g.xs[0], g.xs[g.xs.len() - 1]);
            if let Some(c) = index(&g.xs, cx) {
                push_output_char(&mut names[c], ch.c, unmapped, glyphs);
            }
        }
    }
    let names = names
        .iter()
        .enumerate()
        .map(|(i, n)| col_name(i, n.trim_matches(' ')))
        .collect();
    Some((names, line.bbox))
}

/// Extract the text, matrix and header of a grid.
pub fn extract_table(
    page: &TextPage,
    grid: TableGrid,
    keep: &dyn Fn(u32) -> bool,
    glyphs: bool,
) -> Table {
    let cover = cover(&grid);
    let texts = cell_texts(page, &grid, &cover, keep, glyphs);
    let cols = grid.col_count();
    let matrix: Vec<Vec<String>> = (0..grid.row_count())
        .map(|r| {
            (0..cols)
                .map(|c| match cover[r * cols + c] {
                    NO_CELL => String::new(),
                    k if grid.cells[k as usize].row as usize == r => texts[k as usize].clone(),
                    _ => String::new(),
                })
                .collect()
        })
        .collect();
    let header = match external_header(page, &grid, keep, glyphs) {
        Some((names, bbox)) => TableHeader {
            names,
            external: true,
            bbox: Some(bbox),
        },
        None => TableHeader {
            names: matrix[0]
                .iter()
                .enumerate()
                .map(|(i, n)| col_name(i, n))
                .collect(),
            external: false,
            bbox: None,
        },
    };
    Table {
        grid,
        matrix,
        cover,
        header,
    }
}
