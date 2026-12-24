# 2. Architecture

## Crates

| Crate | Published | Role |
|---|---|---|
| `leafmark` | crates.io | the core: document model, content interpretation, fonts, structured text, Markdown. `#![forbid(unsafe_code)]`, `no_std` + `alloc` by default; `std` and `parallel` (rayon) are features |
| `leafmark-py` | PyPI as `leafmark` (maturin wheel) | PyO3 binding: `leafmark.to_markdown`, `leafmark.open`, `Document`, `Page`, plus the module aliases that make `import leafmark as pymupdf4llm` / `as pymupdf` work for the supported surface |
| `leafmark-wasm` | npm as `@avarok/leafmark` | wasm-bindgen binding for `wasm32-unknown-unknown` (never WASI); single-threaded |
| `leafmark-cli` | crates.io (binary in the core crate, feature `cli`) | `leafmark in.pdf > out.md`, used by the benchmark and the smoke tests |

## Layers (SBIO)

The core never touches a file, the clock, the environment or a thread pool directly.

- **Input** is a byte slice owned by the caller (`Document::from_bytes(Arc<[u8]>)`). Reading a
  path, memory-mapping, `stream=` bytes: all in the bindings.
- **Parallelism** goes through `Executor`, a trait with `map_pages(n, f) -> Vec<T>`. The core
  ships `Sequential`; the `parallel` feature adds `Rayon`. Python passes `Rayon` by default (the
  owner's rule: explicit, set by the binding, never an implicit global); wasm passes
  `Sequential`. Output is identical for every executor (tested).
- **Progress and warnings** go through a `Sink` the binding supplies (Python prints the same
  progress bar the target prints when `show_progress=True`).

## The page pipeline

```
bytes ─► syntax (hayro-syntax: xref, objects, filters, crypto)
      ─► Document: page tree, inheritance, boxes, /Rotate, Info + XMP metadata, outline → TOC
per page (independent, any order, any thread):
      ─► content lexer (ours, zero-copy)  ─► interpreter (graphics + text state)
      ─► glyph run: (unicode, origin, advance, font, size, colour, flags)   [flat Vec, no per-glyph alloc]
      ─► structured text: spans ─► lines ─► blocks              (PyMuPDF grouping rules, spec 03)
      ─► vector boxes: rectangles and strokes kept for table detection, others skipped
      ─► outputs: text | blocks | words | dict    and    Markdown page (spec 01, 02)
document level: header-size table from all pages' size histograms (spec 02), page joining
```

- **Object and filter layer.** `hayro-syntax` 0.8 (Apache-2.0 OR MIT): xref and object
  streams, repair of broken xref tables, all stream filters text needs (Flate, LZW, ASCII85,
  ASCIIHex, RunLength, predictors), and the standard security handler. Used with
  `default-features = false, features = ["std"]` (no image codecs). Chosen because our own
  document engine already depends on it, it is pure Rust, `no_std`-capable and fuzzed against a
  large public corpus. If profiling shows it dominating, the `Syntax` boundary is narrow (get
  object, decode stream) and can be replaced.
- **Content lexer.** Ours: a byte-level scanner over the decoded stream that yields operands
  as borrowed slices and numbers parsed in place, recognises the text operators, `cm`, `q`/`Q`,
  `Do`, `BDC`/`EMC` (for `/ActualText`), `re` and simple `m`/`l`/`S`/`f` for table rules, and
  skips every other operator and inline image data without materialising operands.
- **Fonts.** A per-document cache keyed by object id (`OnceLock` slots, shared read-only across
  threads). Simple fonts: 256-entry Unicode and width tables built from the base encoding,
  `/Differences`, the Adobe Glyph List and, for symbolic fonts, the embedded program's `cmap`
  or CFF charset (read-fonts). Composite fonts: CMap (Identity-H/V, embedded, predefined),
  `/W` and `/DW`, `/CIDToGIDMap`. `/ToUnicode` CMaps override. Standard 14 metrics compiled
  from the Adobe Core14 AFM files. Type3: widths from `/Widths` × `/FontMatrix`.
- **Structured text.** Glyphs are appended to one flat `Vec<Glyph>` per page; spans, lines and
  blocks are index ranges into it. Nothing is allocated per glyph; strings are built once per
  output.
- **Markdown.** Works on the flat page model (blocks, lines, spans with style bits) plus the
  vector boxes; the document-level header table is computed once from all pages' histograms
  before pages are rendered (in parallel) to Markdown and joined in page order.

## Data model (core)

`Glyph { ch: char, x, y, adv: f32, font: FontId, size: f32, color: u32, flags: u8 }` (24 bytes),
`Span { glyphs: Range<u32>, bbox, origin, font, size, color, flags }`, `Line { spans, bbox,
wmode, dir }`, `Block { lines, bbox, kind }`. Coordinates are PyMuPDF's: top-left origin,
y downwards, in the unrotated page's space as spec 03 records.

## Policies

- `unsafe`: forbidden in every leafmark crate. Dependencies may use it (hayro-syntax with its
  `unsafe` feature off, read-fonts, zlib-rs inside hayro's Flate when enabled); listed in NOTICE.
- No silent defaults in production code (PCND): every option has the target's documented default
  set explicitly at the API boundary, in one table (`options.rs`), and nowhere else.
- Errors: a typed `Error` enum; the Python layer maps it to the exception types and messages the
  spec records (`FileNotFoundError`, `pymupdf.FileDataError`-compatible class, `ValueError`,
  `IndexError`).
- Files ≤ 250 lines (CI guard), `cargo clippy -D warnings`, `cargo fmt --check`.
