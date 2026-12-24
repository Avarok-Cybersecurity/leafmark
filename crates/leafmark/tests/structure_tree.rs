//! Structure-tree `/ActualText` lookups through deeper `/ParentTree` shapes: kids with limits,
//! indirect values, inline elements and a cyclic tree.

mod support;

use support::{text, Page};

const CONTENT: &str = "BT /F1 10 Tf 100 700 Td /Span <</MCID 0>> BDC (abc) Tj EMC ( ) Tj \
                       /Span <</MCID 1>> BDC (def) Tj EMC ET";

/// Objects 6.. : root, two elements (7 with ActualText "XY"), the document element, then `rest`.
fn page_with_tree(struct_parents: i64, parent_tree: &str, rest: &[&str]) -> Vec<u8> {
    let pe = format!("/StructParents {struct_parents}");
    let mut p = Page::new(CONTENT);
    p.catalog_extra = "/StructTreeRoot 6 0 R";
    p.page_extra = &pe;
    p.extra_objects = vec![
        format!("<< /Type /StructTreeRoot /K 9 0 R /ParentTree {parent_tree} >>").into_bytes(),
        b"<< /S /Span /P 9 0 R /K 0 /Pg 3 0 R /ActualText (XY) >>".to_vec(),
        b"<< /S /Span /P 9 0 R /K 1 /Pg 3 0 R /ActualText (ZW) >>".to_vec(),
        b"<< /S /Document /K [7 0 R 8 0 R] /P 6 0 R >>".to_vec(),
    ];
    p.extra_objects
        .extend(rest.iter().map(|s| s.as_bytes().to_vec()));
    p.bytes()
}

#[test]
fn value_found_in_second_kid_through_an_indirect_array() {
    let pdf = page_with_tree(
        5,
        "<< /Kids [10 0 R 11 0 R] >>",
        &[
            "<< /Limits [0 3] /Nums [0 [8 0 R 8 0 R] 3 [8 0 R 8 0 R]] >>",
            "<< /Limits [4 9] /Nums [4 [8 0 R 8 0 R] 5 12 0 R] >>",
            "[7 0 R null]",
        ],
    );
    assert_eq!(text(pdf), "XY def\n");
}

#[test]
fn a_key_missing_from_the_tree_leaves_the_glyphs() {
    let pdf = page_with_tree(2, "<< /Nums [0 [7 0 R 8 0 R] 1 [8 0 R 7 0 R]] >>", &[]);
    assert_eq!(text(pdf), "abc def\n");
}

#[test]
fn first_of_two_equal_keys_wins() {
    let pdf = page_with_tree(1, "<< /Nums [1 [7 0 R 8 0 R] 1 [8 0 R 7 0 R]] >>", &[]);
    assert_eq!(text(pdf), "XY ZW\n");
}

#[test]
fn inline_element_dictionaries_are_read() {
    let pdf = page_with_tree(
        0,
        "<< /Nums [0 [<< /S /Span /ActualText (IN) >> 8 0 R]] >>",
        &[],
    );
    assert_eq!(text(pdf), "IN ZW\n");
}

#[test]
fn cyclic_kids_terminate() {
    let pdf = page_with_tree(
        3,
        "10 0 R",
        &[
            "<< /Kids [10 0 R 11 0 R 10 0 R] >>",
            "<< /Kids [10 0 R 11 0 R] /Nums [3 [8 0 R null]] >>",
        ],
    );
    assert_eq!(text(pdf), "ZW def\n");
}
