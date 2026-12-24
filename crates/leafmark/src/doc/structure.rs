//! `/ActualText` of structure elements (§14.7.4, §14.9.4): the reference applies the
//! replacement text of the element a marked-content sequence belongs to, found through the
//! page's `/StructParents` entry in the structure tree's `/ParentTree` number tree.

use alloc::string::String;
use alloc::vec::Vec;

use hayro_syntax::object::{Array, Dict, Object};
use hayro_syntax::Pdf;

use crate::text_string::decode_text_string;

const MAX_DEPTH: u32 = 32;

fn number_tree_lookup<'a>(node: &Dict<'a>, key: i64, depth: u32) -> Option<Object<'a>> {
    if depth > MAX_DEPTH {
        return None;
    }
    if let Some(nums) = node.get::<Array<'a>>(b"Nums") {
        let items: Vec<Object<'a>> = nums.iter::<Object<'a>>().collect();
        for pair in items.chunks(2) {
            if let [Object::Number(k), v] = pair {
                if k.as_f64() as i64 == key {
                    return Some(v.clone());
                }
            }
        }
    }
    let kids = node.get::<Array<'a>>(b"Kids")?;
    for kid in kids.iter::<Dict<'a>>() {
        if let Some(l) = kid.get::<Array<'a>>(b"Limits") {
            let lim: Vec<i64> = l.iter::<i64>().collect();
            if lim.len() == 2 && (key < lim[0] || key > lim[1]) {
                continue;
            }
        }
        if let Some(v) = number_tree_lookup(&kid, key, depth + 1) {
            return Some(v);
        }
    }
    None
}

/// Replacement text per MCID of the page's own content stream; empty when untagged.
pub fn mcid_actual_text(pdf: &Pdf, page: &Dict<'_>) -> Vec<Option<String>> {
    let Some(key) = page.get::<i64>(b"StructParents") else {
        return Vec::new();
    };
    let Some(cat) = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id()) else {
        return Vec::new();
    };
    let Some(tree) = cat
        .get::<Dict<'_>>(b"StructTreeRoot")
        .and_then(|r| r.get::<Dict<'_>>(b"ParentTree"))
    else {
        return Vec::new();
    };
    let Some(Object::Array(elems)) = number_tree_lookup(&tree, key, 0) else {
        return Vec::new();
    };
    let out: Vec<Option<String>> = elems
        .iter::<Object<'_>>()
        .map(|o| match o {
            Object::Dict(d) => d
                .get::<hayro_syntax::object::String<'_>>(b"ActualText")
                .map(|s| decode_text_string(s.as_bytes())),
            _ => None,
        })
        .collect();
    if out.iter().all(Option::is_none) {
        Vec::new()
    } else {
        out
    }
}
