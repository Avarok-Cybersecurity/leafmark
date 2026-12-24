//! `/ActualText` of structure elements (§14.7.4, §14.9.4): the reference applies the
//! replacement text of the element a marked-content sequence belongs to, found through the
//! page's `/StructParents` entry in the structure tree's `/ParentTree` number tree.
//!
//! Each tree node is parsed once per document into an owned [`Node`] (limits, kid references,
//! values as object references) and cached, so later pages descend without re-reading sibling
//! nodes, and a single page reads only the nodes on its own path.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use hayro_syntax::object::{Array, Dict, MaybeRef, ObjRef, Object};
use hayro_syntax::Pdf;

use crate::cache::Cache;
use crate::text_string::decode_text_string;

const MAX_DEPTH: u32 = 32;
/// Cache key of the root node, which may be a direct dictionary.
const ROOT: (u32, i32) = (u32::MAX, -1);

/// One `/ParentTree` value.
#[derive(Debug, Clone)]
enum Entry {
    /// An indirect value (normally an array of structure elements).
    Ref(ObjRef),
    /// An inline array of element references (`None` for anything but a reference).
    Elems(Vec<Option<ObjRef>>),
    /// An inline array holding a direct element dictionary: read through the tree on use.
    Direct,
}

/// One number-tree node: its limits, its own values (first of equal keys) and its kids.
#[derive(Debug, Default)]
pub struct Node {
    limits: Option<(i64, i64)>,
    nums: BTreeMap<i64, Entry>,
    kids: Vec<(u32, i32)>,
}

/// The per-document cache of parsed `/ParentTree` nodes.
pub type ParentCache = Cache<(u32, i32), Node>;

fn tree_root<'a>(pdf: &'a Pdf) -> Option<Dict<'a>> {
    let cat = pdf.xref().get::<Dict<'a>>(pdf.xref().root_id())?;
    cat.get::<Dict<'a>>(b"StructTreeRoot")?
        .get::<Dict<'a>>(b"ParentTree")
}

fn entry_of(v: MaybeRef<Object<'_>>) -> Option<Entry> {
    match v {
        MaybeRef::Ref(r) => Some(Entry::Ref(r)),
        MaybeRef::NotRef(Object::Array(a)) => {
            let mut elems = Vec::new();
            for e in a.raw_iter() {
                match e {
                    MaybeRef::Ref(r) => elems.push(Some(r)),
                    MaybeRef::NotRef(Object::Dict(_)) => return Some(Entry::Direct),
                    MaybeRef::NotRef(_) => elems.push(None),
                }
            }
            Some(Entry::Elems(elems))
        }
        MaybeRef::NotRef(_) => None,
    }
}

impl Node {
    fn parse(d: &Dict<'_>) -> Self {
        let mut n = Self {
            limits: d.get::<Array<'_>>(b"Limits").and_then(|l| {
                let mut it = l.iter::<i64>();
                match (it.next(), it.next(), it.next()) {
                    (Some(lo), Some(hi), None) => Some((lo, hi)),
                    _ => None,
                }
            }),
            ..Self::default()
        };
        if let Some(nums) = d.get::<Array<'_>>(b"Nums") {
            let mut it = nums.raw_iter();
            while let (Some(k), Some(v)) = (it.next(), it.next()) {
                let MaybeRef::NotRef(Object::Number(k)) = k else {
                    continue;
                };
                let key = k.as_f64() as i64;
                if let alloc::collections::btree_map::Entry::Vacant(slot) = n.nums.entry(key) {
                    if let Some(e) = entry_of(v) {
                        slot.insert(e);
                    }
                }
            }
        }
        if let Some(kids) = d.get::<Array<'_>>(b"Kids") {
            n.kids = kids
                .raw_iter()
                .filter_map(|k| k.as_obj_ref().map(|r| (r.obj_number, r.gen_number)))
                .collect();
        }
        n
    }

    fn excludes(&self, key: i64) -> bool {
        self.limits.is_some_and(|(lo, hi)| key < lo || key > hi)
    }
}

struct Lookup<'p> {
    pdf: &'p Pdf,
    cache: &'p ParentCache,
    seen: BTreeSet<(u32, i32)>,
}

impl Lookup<'_> {
    fn node(&self, id: (u32, i32)) -> Arc<Node> {
        self.cache.get_or_insert(id, || {
            let d = if id == ROOT {
                tree_root(self.pdf)
            } else {
                self.pdf
                    .xref()
                    .get::<Dict<'_>>(ObjRef::new(id.0, id.1).into())
            };
            d.map(|d| Node::parse(&d)).unwrap_or_default()
        })
    }

    /// The first entry for `key` in tree order, with the node holding it.
    fn find(&mut self, id: (u32, i32), key: i64, depth: u32) -> Option<((u32, i32), Entry)> {
        if depth > MAX_DEPTH || !self.seen.insert(id) {
            return None;
        }
        let node = self.node(id);
        if depth > 0 && node.excludes(key) {
            return None;
        }
        if let Some(e) = node.nums.get(&key) {
            return Some((id, e.clone()));
        }
        node.kids.iter().find_map(|&k| self.find(k, key, depth + 1))
    }
}

fn actual_text(d: &Dict<'_>) -> Option<String> {
    d.get::<hayro_syntax::object::String<'_>>(b"ActualText")
        .map(|s| decode_text_string(s.as_bytes()))
}

fn from_array(a: &Array<'_>) -> Vec<Option<String>> {
    a.iter::<Object<'_>>()
        .map(|o| match o {
            Object::Dict(d) => actual_text(&d),
            _ => None,
        })
        .collect()
}

/// The inline array for `key`, read from the leaf whose value holds direct dictionaries.
fn direct_value<'a>(pdf: &'a Pdf, leaf: (u32, i32), key: i64) -> Option<Array<'a>> {
    let d = if leaf == ROOT {
        tree_root(pdf)?
    } else {
        pdf.xref()
            .get::<Dict<'a>>(ObjRef::new(leaf.0, leaf.1).into())?
    };
    let mut it = d.get::<Array<'a>>(b"Nums")?.iter::<Object<'a>>();
    while let (Some(k), Some(v)) = (it.next(), it.next()) {
        if let Object::Number(k) = k {
            if k.as_f64() as i64 == key {
                return match v {
                    Object::Array(a) => Some(a),
                    _ => None,
                };
            }
        }
    }
    None
}

/// Replacement text per MCID of the page's own content stream; empty when untagged.
pub fn mcid_actual_text(pdf: &Pdf, cache: &ParentCache, page: &Dict<'_>) -> Vec<Option<String>> {
    let Some(key) = page.get::<i64>(b"StructParents") else {
        return Vec::new();
    };
    let mut l = Lookup {
        pdf,
        cache,
        seen: BTreeSet::new(),
    };
    let out = match l.find(ROOT, key, 0) {
        None => return Vec::new(),
        Some((_, Entry::Ref(r))) => match pdf.xref().get::<Array<'_>>(r.into()) {
            Some(a) => from_array(&a),
            None => return Vec::new(),
        },
        Some((_, Entry::Elems(e))) => e
            .iter()
            .map(|r| {
                r.and_then(|r| pdf.xref().get::<Dict<'_>>(r.into()))
                    .and_then(|d| actual_text(&d))
            })
            .collect(),
        Some((leaf, Entry::Direct)) => match direct_value(pdf, leaf, key) {
            Some(a) => from_array(&a),
            None => return Vec::new(),
        },
    };
    if out.iter().all(Option::is_none) {
        Vec::new()
    } else {
        out
    }
}
