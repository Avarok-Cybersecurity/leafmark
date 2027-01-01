# Announcing leafmark 0.1.0: pymupdf4llm's to_markdown in pure Rust, over 100× faster on one thread

*By [Thomas Braun](https://thomaspbraun.com), founder of Avarok Cybersecurity and creator of the Citadel Protocol. 2026-12-24.*

leafmark is a PDF to Markdown and text extractor written in Rust, with the same Python API as pymupdf4llm 2.3's
`to_markdown` (classic engine) and PyMuPDF 2.3's `get_text`. On a 15-document, 1,883-page public corpus it converts
each document to Markdown **106× to 401× faster than pymupdf4llm's classic engine on one thread** (1.42 s for the whole
corpus against 292.5 s, Apple M3 Max), and `get_text` runs 2.4× to 18× faster than PyMuPDF. It is MIT OR Apache-2.0,
ships as a Python wheel, a Rust crate and a WebAssembly package, and contains no MuPDF code.

```sh
pip install leafmark==0.1.1
```

```python
import leafmark as pymupdf4llm          # was: import pymupdf4llm
md = pymupdf4llm.to_markdown("paper.pdf")
```

## What is leafmark?

A library that reads PDF files and returns Markdown for LLM and retrieval pipelines (headings, bold and italic runs,
lists, ruled tables, multi-column reading order, links, per-page chunks with metadata), or structured text in
PyMuPDF's shapes: plain text, words with boxes, blocks, and the nested `dict` of blocks, lines and spans. Code written
for pymupdf4llm or for PyMuPDF's text extraction changes one import. Everything else, parameters, defaults,
`page_chunks` keys and error messages, stays as it was; [the compatibility table](https://leafmark.avarok.net/docs/compat/)
lists every member.

## How much faster is it than pymupdf4llm?

| document | pages | leafmark, 1 thread | pymupdf4llm 2.3, classic | pymupdf4llm 2.3, default | classic ÷ leafmark |
|---|---:|---:|---:|---:|---:|
| Attention Is All You Need | 15 | 16.1 ms | 1.71 s | 1.82 s | 106× |
| GPT-3 | 75 | 22.6 ms | 7.56 s | 12.4 s | 334× |
| NIST SP 800-53 | 492 | 268 ms | 81.9 s | 55.3 s | 305× |
| ISO 32000-1 | 756 | 642 ms | 112.6 s | 75.1 s | 175× |

Every cell is the median of 5 fresh Python processes, each warmed up on a one-page PDF and then timing one call over
the whole document, including opening it. With all 16 cores leafmark is 125× to 1,071× faster, because pages are
converted in parallel; pymupdf4llm converts one page at a time. The full table for all 15 documents, the raw JSON
lines and the charts are in [the benchmarks](https://leafmark.avarok.net/docs/benchmarks/).

## Is the output the same?

Close, not identical, and measured. Against pymupdf4llm's classic engine, leafmark's Markdown scores 0.940 on character
similarity, 0.948 on reading order, and 0.949 / 0.968 precision / recall on headings (corpus means). For scale,
pymupdf4llm's own default engine scores 0.879 characters against its classic engine. The largest remaining
difference is text inside vector figures, which pymupdf4llm drops in some layouts; the design notes list every known
difference.

## Why is it so much faster?

- **No Python per span.** pymupdf4llm builds its Markdown in Python from PyMuPDF's span dictionaries. leafmark does
  the whole conversion in Rust and returns one string or one chunk per page.
- **Zero-copy reading.** The file is one shared buffer; content streams are lexed in place, and fonts are parsed once
  per document and shared across threads.
- **Parallel pages.** Pages are independent after the document is opened, so they run on a thread pool. The output is
  byte-identical for every thread count.

## What does pymupdf4llm do that leafmark does not?

pymupdf4llm 2.3 defaults to a layout engine driven by a trained neural network whose weights ship inside its wheel.
leafmark reproduces the classic engine, the one selected with `use_layout(False)`, because a trained model's
decisions cannot be reproduced from its behaviour. Page images (`write_images`, `embed_images`) and rendering are not
in 0.1.0; neither is OCR, editing or non-PDF input.

## Why a new implementation?

pymupdf4llm and PyMuPDF wrap MuPDF, which is licensed under the AGPL-3.0 or a commercial licence. leafmark was written
independently, from a behavioural specification, the public documentation and ISO 32000, and is licensed MIT OR
Apache-2.0, so it can go into closed-source products and hosted services. The core is `no_std` with no `unsafe`
code, and compiles to WebAssembly for browsers and Node (`npm install --save-exact @avarok/leafmark@0.1.1`).

## What this does not prove

One machine (an Apple M3 Max shared with other work, load recorded per cell), one corpus of 15 born-digital PDFs, and
the classic engine only. Scanned PDFs, forms and right-to-left scripts are not in the corpus.

## Links

- Site and docs: [leafmark.avarok.net](https://leafmark.avarok.net)
- Source: [github.com/Avarok-Cybersecurity/leafmark](https://github.com/Avarok-Cybersecurity/leafmark)
- PyPI: [pypi.org/project/leafmark](https://pypi.org/project/leafmark/) · crates.io:
  [crates.io/crates/leafmark](https://crates.io/crates/leafmark) · npm:
  [@avarok/leafmark](https://www.npmjs.com/package/@avarok/leafmark)
- leafmark is published by [Avarok](https://avarok.net), whose main product, [Citadel Workspace](https://work.avarok.net),
  is an end-to-end encrypted, post-quantum workspace for teams. Follow [@tbraun96](https://x.com/tbraun96) for releases.
