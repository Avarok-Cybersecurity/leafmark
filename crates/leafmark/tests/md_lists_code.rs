//! Spec 02 A4 (lists) and A5 (code blocks).
mod page_builder;

use leafmark::markdown::Options;
use page_builder::*;

#[test]
fn a4_1_to_a4_4_bullets_numbers_and_blank_lines() {
    let mut b = PageBuilder::new(612.0, 792.0);
    let lines = [
        "\u{2022} First",
        "\u{2022} Second",
        "- dash",
        "* star",
        "1. numbered one",
        "2. numbered two",
        "a) letter item",
        "\u{25a0} square bullet",
    ];
    for (k, l) in lines.iter().enumerate() {
        b.text(72.0, 100.0 + 14.0 * k as f32, l, 11.0);
    }
    assert_eq!(
        md(b.finish()),
        "- First\n\n- Second\n\n- dash\n\n- star\n1. numbered one\n2. numbered two\na) letter item\n\n- square bullet\n\n\n"
    );
}

#[test]
fn a4_2_no_space_after_the_bullet_is_not_a_list() {
    let mut b = PageBuilder::new(612.0, 792.0);
    for (k, l) in [
        "-dash",
        "*star",
        "\u{2022}no space",
        "of course",
        "o item",
        "+ plus",
    ]
    .iter()
    .enumerate()
    {
        b.text(72.0, 100.0 + 14.0 * k as f32, l, 11.0);
    }
    assert_eq!(
        md(b.finish()),
        "-dash\n*star\n\u{2022}no space\nof course\n\n- item\n+ plus\n\n\n"
    );
}

#[test]
fn a4_1_bullet_as_its_own_rejoined_line() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "\u{2022}", 11.0)
        .text(90.0, 100.0, "Separate glyph", 11.0);
    assert_eq!(md(b.finish()), "- Separate glyph\n\n\n");
}

#[test]
fn a4_5_lone_bullet_glyph_is_dropped() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "before", 11.0)
        .text(72.0, 114.0, "o", 11.0)
        .text(72.0, 128.0, "after", 11.0);
    assert_eq!(md(b.finish()), "before\nafter\n\n\n");
}

fn code_page(header: bool) -> leafmark::stext::model::TextPage {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.text(72.0, 100.0, "intro", 11.0).block();
    for (k, l) in ["    indented code", "      deeper", "back"]
        .iter()
        .enumerate()
    {
        b.line(72.0, 118.0 + 14.0 * k as f32, &[s(l, 11.0).mono()]);
    }
    // Box gaps stay below half a line height, so blocks are separated by one blank line.
    let mut y = 164.0;
    if header {
        b.block().line(
            72.0,
            174.0,
            &[
                s("Heading Bold Big", 20.0).bold(),
                s(" Heading Italic Big", 20.0).italic(),
            ],
        );
        y = 194.0;
    }
    b.block().text(72.0, y, "after", 11.0);
    b.block().text(
        72.0,
        y + 300.0,
        "filler text making eleven point the body size of this page",
        11.0,
    );
    b.finish()
}

#[test]
fn a5_1_a5_2_monospaced_lines_are_fenced_and_trimmed() {
    let out = md(code_page(false));
    assert!(
        out.starts_with("intro\n\n```\nindented code\ndeeper\nback\n```\n\nafter\n"),
        "{out:?}"
    );
}

#[test]
fn a5_1_inline_styles_are_dropped_inside_a_fence() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.line(
        72.0,
        100.0,
        &[
            s("all mono line ", 11.0).mono(),
            s("with bold", 11.0).mono().bold(),
        ],
    );
    assert_eq!(md(b.finish()), "```\nall mono line with bold\n```\n\n\n");
}

#[test]
fn a5_3_new_block_inside_code_gives_an_empty_line() {
    let mut b = PageBuilder::new(612.0, 792.0);
    b.line(72.0, 100.0, &[s("a = 1", 11.0).mono()])
        .block()
        .line(72.0, 140.0, &[s("b = 2", 11.0).mono()]);
    assert_eq!(md(b.finish()), "```\na = 1\n\nb = 2\n```\n\n\n");
}

#[test]
fn a5_4_header_after_code_lands_inside_the_fence() {
    let out = md(code_page(true));
    assert!(
        out.contains("```\nindented code\ndeeper\nback\n\n# **Heading Bold Big** _Heading Italic Big_\n\n```\n"),
        "{out:?}"
    );
}

#[test]
fn a5_5_ignore_code_wraps_each_mono_line_inline() {
    let o = Options {
        ignore_code: true,
        ..Options::default()
    };
    let out = md_with(&[PageData::new(code_page(false))], &o);
    assert!(
        out.starts_with("intro\n\n`indented code`\n`deeper`\n`back`\n\nafter\n"),
        "{out:?}"
    );
}

/// Measured: a list marker is indented by its line's offset from the column box in mean
/// character widths, halved by A2.7's pair pass; a later span starting with a bullet becomes a
/// marker at the same indent (gpt3's `**2D+** – The model`).
#[test]
fn list_markers_are_indented_by_the_line_offset() {
    let page = |x: f32| {
        let mut b = PageBuilder::new(612.0, 792.0);
        b.text(
            72.0,
            100.0,
            "An anchor paragraph wide enough to set the column edge",
            11.0,
        );
        b.block().text(x, 130.0, "\u{2022} item", 11.0);
        b.block().line(
            x,
            160.0,
            &[s("term", 11.0).bold(), s("\u{2022} meaning", 11.0).gap(6.0)],
        );
        md(b.finish())
    };
    let out = page(110.0);
    assert!(out.contains("\n\n    - item\n"), "{out:?}");
    assert!(out.contains("\n**term**    - meaning\n"), "{out:?}");
    // Negative control: at the column edge there is no indent.
    let out = page(72.0);
    assert!(out.contains("\n\n- item\n"), "{out:?}");
    assert!(out.contains("\n**term** - meaning\n"), "{out:?}");
}
