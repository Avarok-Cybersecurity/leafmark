//! Compiles the Adobe Glyph List and the Core14 AFM metrics (in `data/`, licences beside them)
//! into static tables in `OUT_DIR`. Runs at build time only; the library never reads files.

use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

const STD14: [&str; 14] = [
    "Courier",
    "Courier-Bold",
    "Courier-BoldOblique",
    "Courier-Oblique",
    "Helvetica",
    "Helvetica-Bold",
    "Helvetica-BoldOblique",
    "Helvetica-Oblique",
    "Symbol",
    "Times-Bold",
    "Times-BoldItalic",
    "Times-Italic",
    "Times-Roman",
    "ZapfDingbats",
];

fn main() {
    let data = Path::new(&env::var("CARGO_MANIFEST_DIR").expect("manifest dir")).join("data");
    let out = Path::new(&env::var("OUT_DIR").expect("out dir")).to_path_buf();
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=data");

    let mut agl = String::new();
    glyph_list(&mut agl, "AGL", &data.join("agl/glyphlist.txt"));
    glyph_list(&mut agl, "ZAPF", &data.join("agl/zapfdingbats.txt"));
    glyph_list(&mut agl, "SUPPLEMENT", &data.join("agl/supplement.txt"));
    fs::write(out.join("agl_table.rs"), agl).expect("write agl");

    let mut afm = String::new();
    afm.push_str("pub(super) static FONTS: [Std14Data; 14] = [\n");
    for name in STD14 {
        let text = fs::read_to_string(data.join(format!("afm/{name}.afm"))).expect("afm");
        afm_entry(&mut afm, name, &text);
    }
    afm.push_str("];\n");
    fs::write(out.join("afm_table.rs"), afm).expect("write afm");
}

/// `name;XXXX YYYY` lines → a name-sorted `&[(&str, &str)]`.
fn glyph_list(out: &mut String, ident: &str, path: &Path) {
    let text = fs::read_to_string(path).expect("glyph list");
    let mut rows: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let (name, hex) = line.split_once(';').expect("glyph list row");
        let value: String = hex
            .split_whitespace()
            .map(|h| char::from_u32(u32::from_str_radix(h, 16).expect("hex")).expect("scalar"))
            .collect();
        rows.push((name.to_string(), value));
    }
    // Stable by name: for names listed twice the first line wins, as in the list's own order.
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.dedup_by(|a, b| a.0 == b.0);
    writeln!(out, "pub(super) static {ident}: &[(&str, &str)] = &[").unwrap();
    for (n, v) in rows {
        writeln!(out, "    ({n:?}, {v:?}),").unwrap();
    }
    out.push_str("];\n");
}

/// One `Std14Data { name, widths: &[(glyph, width)] sorted, encoding: [&str; 256], bbox }`.
fn afm_entry(out: &mut String, name: &str, text: &str) {
    let mut widths: Vec<(String, u16)> = Vec::new();
    let mut enc: Vec<String> = vec![String::new(); 256];
    let mut bbox = [0i32; 4];
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("FontBBox ") {
            for (i, v) in rest.split_whitespace().take(4).enumerate() {
                bbox[i] = v.parse().expect("bbox");
            }
        }
        if !line.starts_with("C ") {
            continue;
        }
        let mut code = -1i32;
        let mut wx = 0u16;
        let mut n = String::new();
        for field in line.split(';') {
            let f: Vec<&str> = field.split_whitespace().collect();
            match f.as_slice() {
                ["C", c] => code = c.parse().expect("code"),
                ["WX", w] => wx = w.parse().expect("width"),
                ["N", g] => n = (*g).to_string(),
                _ => {}
            }
        }
        if (0..256).contains(&code) {
            enc[code as usize] = n.clone();
        }
        widths.push((n, wx));
    }
    widths.sort();
    writeln!(
        out,
        "    Std14Data {{\n        name: {name:?},\n        bbox: {bbox:?},"
    )
    .unwrap();
    out.push_str("        widths: &[");
    for (g, w) in &widths {
        write!(out, "({g:?}, {w}),").unwrap();
    }
    out.push_str("],\n        encoding: [");
    for g in &enc {
        write!(out, "{g:?},").unwrap();
    }
    out.push_str("],\n    },\n");
}
