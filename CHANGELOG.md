# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Documentation

- Every shown install line pins the exact version, and [docs/DEPENDENCIES.md](docs/DEPENDENCIES.md) counts the
  dependencies on all levels beside those of pymupdf4llm. CI checks the pins.

## [0.1.1] - 2026-12-24

### Fixed

- `convert::ConvertError` implements `std::error::Error` (with `source`) under the `std` feature,
  so the README's Rust quick start, which uses `?` into `Box<dyn Error>`, compiles; a test now
  holds it in that shape.
- The npm release workflow creates its pack directory before `npm pack`, so the WebAssembly
  package is published; 0.1.0 reached crates.io only.

## [0.1.0] - 2026-12-24

### Added

- `to_markdown` with pymupdf4llm 2.3's classic-engine signature, defaults, `page_chunks` records
  and errors: header levels from font sizes (`IdentifyHeaders`) or the outline (`TocHeaders`),
  bold, italic and monospace runs, lists, ruled tables, multi-column reading order, links,
  `margins`, `pages`, `hdr_info`, `table_strategy`, `extract_words`, `force_text`,
  `ignore_code`, `page_width` / `page_height`, plus `threads=` for parallel pages with output
  identical for every thread count.
- PyMuPDF 2.3's text surface: `open` / `Document` (path or bytes, page count, metadata,
  `get_toc`, passwords, `tobytes`), `Page.get_text("text" | "words" | "blocks" | "dict" |
  "rawdict" | "json" | "rawjson")` with `clip`, `flags`, `sort` and `delimiters`, `Rect` and
  `Point`, and `Document.get_text_pages` for every page at once.
- PDF reading: classic and stream cross-references, object streams, Flate/LZW/ASCII filters,
  RC4 and AES-128/256 decryption (revisions 2 to 6), Type 1, TrueType, CFF and Type 3 fonts,
  ToUnicode CMaps, the standard 14 font metrics.
- The Rust crate (`no_std` + `alloc` core, `std` and `parallel` features, `cli` for the
  `leafmark` command), the Python wheel (abi3, CPython 3.9+), and the WebAssembly package
  `@avarok/leafmark` (MuPDF.js-shaped `Document` / `Page` / `StructuredText` plus `toMarkdown`).
- Benchmarks against pymupdf4llm 2.3, PyMuPDF 2.3 and pdf_oxide on a fixed 15-document corpus,
  with Markdown fidelity against pymupdf4llm's classic engine.

[Unreleased]: https://github.com/Avarok-Cybersecurity/leafmark/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/Avarok-Cybersecurity/leafmark/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/Avarok-Cybersecurity/leafmark/releases/tag/v0.1.0
