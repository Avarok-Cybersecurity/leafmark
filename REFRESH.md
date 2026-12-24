# leafmark — refresh record

Target: **MuPDF** as used through PyMuPDF (`pymupdf`), **pymupdf4llm**, npm `mupdf`, crates `mupdf`.
Scope (owner, 2026-12-24): PDF → text / Markdown first, pymupdf4llm-compatible `to_markdown`,
plus the PyMuPDF text surface it relies on (`open`, `page_count`, `metadata`, `get_toc`,
`page.get_text("text"|"dict"|"blocks"|"words")`). Rendering (`get_pixmap`) is phase 2.
Ships as a Rust crate, a Python wheel (PyO3/maturin) and a wasm build.

## Phase 0 — recon (2026-12-23)

| Fact | Value | Source |
|---|---|---|
| Ecosystem | PyPI first (wheel), crates.io (core), npm (wasm) | owner brief |
| pymupdf | 2.3, "Dual Licensed - GNU AFFERO GPL 3.0 or Artifex Commercial License" | installed metadata, `.venv-ref` |
| pymupdf4llm | 2.3; metadata licence field empty (spec agent to confirm from the licence file) | installed metadata |
| Downloads | PyMuPDF ~187M/month, pymupdf4llm ~92M/month (owner brief); scan.mjs: pymupdf4llm 78.4M/month | `scan.mjs --ecosystem pypi` 2026-12-23 |
| npm `mupdf` | ~5.3M/month, AGPL (scan: licence strong) | owner brief, scan.mjs |
| crates `mupdf` | ~145k / 90 days, AGPL bindings | owner brief |
| Permissive alternatives | pdf_oxide 0.3.79 (MIT OR Apache-2.0, Rust + Python), pypdf 7.4.2 (BSD-3), pdfplumber 0.11.11 (MIT) | installed metadata |
| Our own code checked | `citadel-docs/crates/cdoc-pdf` reads PDFs only for page boxes and incremental updates, through `hayro-syntax 0.8` (Apache-2.0 OR MIT). No text extractor or renderer to reuse; the reusable decision is hayro-syntax as the object/xref/filter/crypto layer. `cdoc-shape` / `cdoc-paint` use ttf-parser (useful for embedded-font cmaps). | read 2026-12-23 |
| Rendering, phase 2 | hayro (Apache-2.0 OR MIT) is a pure-Rust renderer over the same syntax crate: candidate for `get_pixmap` | crates.io |

Recon timings (one run each, load 8.9, not the published benchmark; `bench/recon-ref.jsonl`,
`bench/scripts/recon_ref.py`): pymupdf4llm 2.3 `to_markdown` costs 0.10–0.17 s per page
(attention 15 pp 2.03 s; gpt3 75 pp 12.97 s; iso32000 756 pp 77.0 s); PyMuPDF `get_text("text")`
costs 1.7–3 ms per page and `get_text("dict")` 6–30 ms per page.

pdf_oxide 0.3.79 (permissive, Rust) for comparison (`bench/recon-oxide.jsonl`): its own
Markdown on iso32000 in 3.83 s (≈20× pymupdf4llm) and text at PyMuPDF's speed (1.22 s vs 1.31 s).
So a fast permissive PDF→Markdown already exists; it is not output- or API-compatible with
pymupdf4llm / PyMuPDF. leafmark's honest differentiator is **drop-in compatibility (same API,
same Markdown) at a large speed-up, single-threaded and on cores**; pdf_oxide goes into "How it
compares" and the benchmark as an alternative, and leafmark should also beat it on the
same workloads.

**Mechanism (gate).** to_markdown spends ~50× more per page than MuPDF's own text extraction,
i.e. almost all of its time is Python-side layout analysis over per-span dicts. Doing that
analysis in Rust over flat span arrays (no per-span objects), and pages in parallel (pymupdf4llm
is single-threaded), gives a credible ≥10× single-threaded and more on cores. `get_text` itself
is MuPDF C at ~2 ms/page: matching it single-threaded needs a lean pipeline (skip non-text
operators in a dedicated zero-copy content lexer, lazy object loading, zlib-rs inflate); parallel
pages win on cores. Predicted: to_markdown ≥ 20× single-threaded; get_text("text") 1.0–1.5×
single-threaded, ≥ 5× on 16 cores. API: `to_markdown` + ~10 PyMuPDF members: small enough to
match exactly. **Gate: green.**

## Phase 1 — provenance

Verdict: **strong copyleft (AGPL-3.0)** for PyMuPDF/MuPDF → full clean room (references/clean-room.md).
- Implementer: the software-refresher agent (this record's author) and every implementation
  subagent it spawns. They never open MuPDF, PyMuPDF or pymupdf4llm source, site-packages `.py`
  files, tarballs, or web pages showing that source.
- Spec agent: a separate Opus agent, brief = clean-room.md §2; writes `docs/spec/` + `docs/spec/SOURCES.md`.
- Behaviour from: public docs, ISO 32000-1 (Adobe's free PDF32000_2008.pdf copy), Adobe AFM
  files / glyph list (their licences), black-box runs of the installed pymupdf 2.3 / pymupdf4llm 2.3.

## Phase 2 — name

Chosen: **leafmark** (a leaf, i.e. a page, into Markdown). Checked 2026-12-23: crates.io 404,
PyPI 404, npm `leafmark` 404 and `@avarok/leafmark` 404, `gh repo view Avarok-Cybersecurity/leafmark`
fails, `dig leafmark.avarok.net` empty. Rejected: quire, folio, glean, sift, vellum, carta, verso,
papyr, inkwell (taken on crates/PyPI/npm); pagemill (free, but Adobe PageMill is a past product
name); leafcut, markleaf, textleaf, pdfwise (free, weaker).

## Open
- Everything from phase 1 onward.
