# 1. Interface

## What is matched

| Ecosystem | Package | Surface | Migration |
|---|---|---|---|
| Python | `leafmark` (PyPI) | pymupdf4llm 2.3 `to_markdown` (classic engine) and the PyMuPDF 2.3 text surface: `open`, `Document` (`page_count`, `len`, iteration, indexing, `load_page`, `metadata`, `get_toc`, `is_encrypted`, `needs_pass`, `authenticate`, `close`, context manager), `Page` (`number`, `rect`, `rotation`, `mediabox`, `cropbox`, `get_text` for `"text"`, `"blocks"`, `"words"`, `"dict"`), the `TEXT_*` constants and the exception classes | `import leafmark as pymupdf4llm` or `import leafmark as pymupdf` |
| Rust | `leafmark` (crates.io) | the same operations, idiomatic: `Document::from_bytes`, `page_count`, `metadata`, `toc`, `Page::text`, `words`, `blocks`, `text_page`, `markdown::to_markdown` | new API (the `mupdf` crate's names guided ours, spec 04) |
| JS / wasm | `@avarok/leafmark` (npm) | `toMarkdown(bytes, options)` plus a MuPDF.js-shaped subset: `Document.openDocument`, `countPages`, `loadPage`, `getMetaData`, `loadOutline`, `toStructuredText(options).asText()/asJSON()` | new API |

The Python package is the drop-in: one changed import. The Rust and JS APIs are leafmark's own,
named after the `mupdf` crate and MuPDF.js where that helps people find them.

## Questionable choices, and the choice made

1. **Which pymupdf4llm engine?** 2.3 defaults to a machine-learned layout model (ONNX weights
   inside the AGPL wheel). Its output cannot be reproduced without those weights. leafmark
   reproduces the **classic** engine (`use_layout(False)`): deterministic, documented, and what
   pymupdf4llm 0.x and 1.x produced. `leafmark.use_layout(False)` is accepted; `use_layout(True)`
   raises `NotImplementedError` with the reason, never silently ignored. Benchmarks report both
   engines as contenders; fidelity is measured against the classic engine and, for information,
   against the default.
2. **Layout-only functions** (`to_text`, `to_json`, `to_chunks`): in classic mode pymupdf4llm
   raises `NotImplementedError("Function 'to_text' is only available in PyMuPDF-Layout mode")`;
   leafmark raises the same.
3. **Images.** `write_images` / `embed_images` need page rendering (phase 2). They raise
   `NotImplementedError` naming phase 2 instead of producing different output. The default
   (`False`) path, with picture placeholders as classic emits them, is supported.
4. **Threads.** pymupdf4llm has no thread control. leafmark adds one keyword, `threads`
   (`None` = all cores, documented at the API boundary; `1` = single-threaded). Output is
   identical for every value.
5. **Inputs.** `to_markdown` accepts a path (`str` / `os.PathLike`), a `leafmark.Document`, or any
   object with a `tobytes()` method (a `pymupdf.Document`, so existing code that opens with
   PyMuPDF keeps working). Non-PDF inputs (EPUB, XPS, images, text) are refused with
   `FileDataError`; PyMuPDF opens them, leafmark is a PDF library.
6. **Unknown keywords** are ignored by pymupdf4llm. leafmark ignores the same set of documented
   but irrelevant ones (`page_width`, `page_height`, `filename`, `dpi` when no images are
   written) and also ignores unknown keywords, matching the target; COMPAT.md lists them.
7. **Errors.** Exception classes with PyMuPDF's names (`FileNotFoundError`, `FileDataError`,
   `EmptyFileError`, all subclasses of `RuntimeError`, as in PyMuPDF) and the exact messages spec
   03 records.
8. **Rendering** (`get_pixmap`) and editing are out of scope for 0.1 (design chapter 9).
