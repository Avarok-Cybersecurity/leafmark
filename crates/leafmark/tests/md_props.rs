//! Property tests over generated pages.
mod page_builder;

use leafmark::markdown::{to_markdown, DocumentInput, Options, PageInput, Rayon, Sequential};
use page_builder::*;
use proptest::prelude::*;

fn arb_span() -> impl Strategy<Value = S> {
    (
        "[a-zA-Z0-9 \\-\r\t\u{a0}•|*_]{0,12}",
        prop::sample::select(vec![2.0f32, 8.0, 11.0, 14.0, 24.0]),
        0u32..32,
    )
        .prop_map(|(t, size, flags)| {
            let mut sp = s(&t, size);
            sp.flags = flags;
            sp
        })
}

fn arb_page() -> impl Strategy<Value = PageData> {
    prop::collection::vec(
        (
            prop::collection::vec(arb_span(), 1..4),
            0.0f32..500.0,
            20.0f32..780.0,
            any::<bool>(),
        ),
        0..25,
    )
    .prop_map(|lines| {
        let mut b = PageBuilder::new(612.0, 792.0);
        for (spans, x, y, new_block) in lines {
            if new_block {
                b.block();
            }
            b.line(x, y, &spans);
        }
        PageData::new(b.finish())
    })
}

fn run<E: leafmark::markdown::Executor>(pages: &[PageData], e: &E) -> String {
    let inputs: Vec<PageInput<'_>> = pages
        .iter()
        .enumerate()
        .map(|(i, p)| PageInput {
            number: i as u32,
            rotation: 0,
            text: &p.text,
            drawings: &p.drawings,
            links: &[],
            images: &[],
        })
        .collect();
    to_markdown(
        &DocumentInput {
            pages: &inputs,
            toc: &[],
        },
        &Options::default(),
        e,
    )
    .unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn output_is_clean(pages in prop::collection::vec(arb_page(), 1..3)) {
        let out = run(&pages, &Sequential);
        prop_assert!(!out.contains('\r'));
        prop_assert!(!out.contains('\t'));
        prop_assert!(!out.starts_with('\n'), "{:?}", out);
        for line in out.lines() {
            prop_assert_eq!(line, line.trim_end_matches(' '));
            // Only a list marker is indented (measured: by its line's offset in the column).
            let body = line.trim_start_matches(' ');
            prop_assert!(body.len() == line.len() || body.starts_with("- "), "{:?}", line);
        }
    }

    #[test]
    fn executors_agree(pages in prop::collection::vec(arb_page(), 1..4)) {
        prop_assert_eq!(run(&pages, &Sequential), run(&pages, &Rayon));
    }

    #[test]
    fn table_rows_have_one_cell_per_column(cols in 2usize..6, rows in 2usize..6, seed in any::<u64>()) {
        let xs: Vec<f32> = (0..=cols).map(|c| 50.0 + 80.0 * c as f32).collect();
        let ys: Vec<f32> = (0..=rows).map(|r| 100.0 + 20.0 * r as f32).collect();
        // A ruled grid with no text is not a table (measured), so the first cell always has text.
        let seed = seed | 1;
        let mut b = PageBuilder::new(612.0, 792.0);
        for (r, y) in ys[..rows].iter().enumerate() {
            b.block();
            for (c, x) in xs[..cols].iter().enumerate() {
                if (seed >> ((r * cols + c) % 64)) & 1 == 1 {
                    b.text(x + 3.0, y + 14.0, "cell", 11.0);
                }
            }
        }
        let mut p = PageData::new(b.finish());
        p.drawings = grid(&xs, &ys);
        let out = run(&[p], &Sequential);
        let table: Vec<&str> = out.lines().filter(|l| l.starts_with('|')).collect();
        prop_assert_eq!(table.len(), rows + 1);
        for l in table {
            prop_assert_eq!(l.matches('|').count(), cols + 1);
        }
    }
}
