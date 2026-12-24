//! Destinations (§12.3.2): explicit arrays, named destinations via `/Dests` or the `/Names`
//! tree, and page-object → index lookup.

use alloc::vec::Vec;

use hayro_syntax::object::{Array, Dict, Object, ObjectIdentifier};
use hayro_syntax::Pdf;

/// A resolved destination.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dest {
    /// 0-based page.
    pub page: u32,
    /// `/XYZ` left and top in PDF user space, when given.
    pub left: Option<f32>,
    /// Top.
    pub top: Option<f32>,
    /// Zoom (0 when unspecified).
    pub zoom: f32,
}

/// Page object id → index.
pub struct PageIndex(Vec<((i32, i32), u32)>);

impl PageIndex {
    /// Builds the index.
    pub fn new(pdf: &Pdf) -> Self {
        let mut v: Vec<((i32, i32), u32)> = pdf
            .pages()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                p.raw()
                    .obj_id()
                    .map(|o| ((o.obj_number, o.gen_number), i as u32))
            })
            .collect();
        v.sort();
        Self(v)
    }

    fn get(&self, id: ObjectIdentifier) -> Option<u32> {
        let k = (id.obj_number, id.gen_number);
        self.0
            .binary_search_by_key(&k, |e| e.0)
            .ok()
            .map(|i| self.0[i].1)
    }
}

fn from_array(a: &Array<'_>, pages: &PageIndex) -> Option<Dest> {
    let mut it = a.raw_iter();
    let first = it.next()?;
    let page = match first {
        hayro_syntax::object::MaybeRef::Ref(r) => pages.get(r.into())?,
        hayro_syntax::object::MaybeRef::NotRef(o) => {
            o.into_number().map(|n| n.as_i64().max(0) as u32)?
        }
    };
    let vals: Vec<Object<'_>> = a.iter::<Object<'_>>().skip(1).collect();
    let num = |i: usize| vals.get(i).and_then(|o| o.clone().into_f32());
    let is_xyz = matches!(vals.first(), Some(Object::Name(n)) if n.as_str() == "XYZ");
    Some(if is_xyz {
        Dest {
            page,
            left: num(1),
            top: num(2),
            zoom: num(3).unwrap_or(0.0),
        }
    } else {
        Dest {
            page,
            left: None,
            top: None,
            zoom: 0.0,
        }
    })
}

fn name_tree_lookup<'a>(node: &Dict<'a>, key: &[u8], depth: u32) -> Option<Object<'a>> {
    if depth > 32 {
        return None;
    }
    if let Some(names) = node.get::<Array<'a>>(b"Names") {
        let items: Vec<Object<'a>> = names.iter::<Object<'a>>().collect();
        for pair in items.chunks(2) {
            if let [Object::String(k), v] = pair {
                if k.as_bytes() == key {
                    return Some(v.clone());
                }
            }
        }
    }
    let kids = node.get::<Array<'a>>(b"Kids")?;
    for kid in kids.iter::<Dict<'a>>() {
        if let Some(l) = kid.get::<Array<'a>>(b"Limits") {
            let lim: Vec<hayro_syntax::object::String<'_>> = l.iter().collect();
            if lim.len() == 2 && (key < lim[0].as_bytes() || key > lim[1].as_bytes()) {
                continue;
            }
        }
        if let Some(v) = name_tree_lookup(&kid, key, depth + 1) {
            return Some(v);
        }
    }
    None
}

/// Resolves a destination object (array, name or string). Returns the name for named ones.
pub fn resolve<'a>(pdf: &'a Pdf, dest: Object<'a>, pages: &PageIndex) -> Option<Dest> {
    let named: Option<Vec<u8>> = match &dest {
        Object::Array(a) => return from_array(a, pages),
        Object::Name(n) => Some(n.as_str().as_bytes().to_vec()),
        Object::String(s) => Some(s.as_bytes().to_vec()),
        _ => None,
    };
    let key = named?;
    let cat = pdf.xref().get::<Dict<'a>>(pdf.xref().root_id())?;
    let found = cat
        .get::<Dict<'a>>(b"Dests")
        .and_then(|d| d.get::<Object<'a>>(&key))
        .or_else(|| {
            let tree = cat.get::<Dict<'a>>(b"Names")?.get::<Dict<'a>>(b"Dests")?;
            name_tree_lookup(&tree, &key, 0)
        })?;
    match found {
        Object::Array(a) => from_array(&a, pages),
        Object::Dict(d) => d.get::<Array<'a>>(b"D").and_then(|a| from_array(&a, pages)),
        _ => None,
    }
}
