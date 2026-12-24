# 3. Where the speed comes from

## What recon measured (phase 0)

One run per document on the benchmark machine (load 8.9), `bench/recon-ref.jsonl`:

| Path | Cost per page |
|---|---|
| pymupdf4llm 2.3 `to_markdown` | 0.10–0.17 s (lora, table-heavy: 0.63 s) |
| PyMuPDF 2.3 `get_text("dict")` | 6–30 ms |
| PyMuPDF 2.3 `get_text("text")` | 1.7–3.0 ms |

`to_markdown` costs about fifty times MuPDF's own text extraction. Almost all of it is spent
after extraction: building a Python dictionary per span and line, sorting, clustering and
formatting in Python, and table detection over vector graphics, one page at a time on one core.

## Mechanisms

1. **No per-span objects.** leafmark keeps a page as one flat glyph array with index ranges for
   spans, lines and blocks. Layout analysis (header sizes, columns, lists, code, tables) runs over
   those arrays in Rust. Expected effect: most of the 50× gap, single-threaded.
2. **Pages in parallel.** After the document is opened, pages share only read-only state (xref,
   font cache filled once per font). Interpretation, grouping and Markdown run per page on the
   executor; only the header-size table is a document-level reduction (a histogram merge).
   pymupdf4llm and PyMuPDF are single-threaded per document.
3. **Lean content interpretation.** A dedicated lexer that recognises the ~25 operators text
   and table detection need and skips the rest (paths, images, shading) without building
   operand objects; figure-heavy arXiv pages are mostly path operators.
4. **Inflate.** Content streams are Flate; hayro-syntax's decoder, or zlib-rs (SIMD, pure Rust)
   behind its `unsafe` feature if profiling shows inflate dominating. Decision by measurement.
5. **Lazy everything.** Only the pages requested are parsed; fonts are built on first use; for
   `pages=[...]` the rest of the document is never touched beyond the page tree.

## Predicted numbers (to be checked against phase 5)

| Workload | Single-threaded | 16 cores |
|---|---|---|
| `to_markdown`, arXiv paper | ≥ 20× pymupdf4llm | ≥ 100× |
| `to_markdown`, 500–750-page report | ≥ 20× | ≥ 150× |
| `get_text("text")` per page | 1.0–1.5× PyMuPDF | ≥ 5× |
| `get_text("dict")` | ≥ 3× (no Python dict per span until asked) | ≥ 10× |

## The single-thread rule

The owner's standing rule: leafmark must also win on one core, not only on all of them. Every
benchmark is reported at `threads=1` and at all cores, separately, and the README headline is the
single-threaded number. Profiling (`cargo flamegraph` / `samply` on `leafmark-cli --threads 1`)
drives each optimisation; no optimisation is merged without a before/after line in
`bench/results/`.

## Stopping rule

Ship gate: `to_markdown` ≥ 2× pymupdf4llm single-threaded on the headline workload at the
fidelity gate (05-proof.md). If `get_text("text")` loses single-threaded to PyMuPDF after three
profile-driven rounds, the README says so in the table and in "What this does not prove"; it is
not dropped.
