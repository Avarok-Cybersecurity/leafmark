<div align="center">

<picture>
<source media="(prefers-color-scheme: dark)" srcset="assets/mark-ondark.svg"> <img src="assets/mark.svg"
alt="leafmark" height="72">
</picture>

# leafmark

**A drop-in for pymupdf4llm's `to_markdown`, and PyMuPDF's `get_text`, in pure Rust: PDF to Markdown for LLM pipelines, for Python, Rust and WebAssembly.**

The same `to_markdown(doc, pages=..., page_chunks=..., ...)` call, options, `page_chunks` records and
errors as pymupdf4llm 2.3's classic engine, and the same `open` / `page.get_text("text" | "words" |
"blocks" | "dict")` results as PyMuPDF 2.3, with no C library. MIT OR Apache-2.0, no `unsafe`.

[![PyPI](https://img.shields.io/pypi/v/leafmark?style=flat-square&color=3f6212)](https://pypi.org/project/leafmark/)
[![docs.rs](https://img.shields.io/docsrs/leafmark?style=flat-square)](https://docs.rs/leafmark)
[![CI](https://img.shields.io/github/actions/workflow/status/Avarok-Cybersecurity/leafmark/ci.yml?branch=main&label=CI&style=flat-square)](https://github.com/Avarok-Cybersecurity/leafmark/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square)](#license)
[![python](https://img.shields.io/badge/python-%3E%3D3.9-3776AB?style=flat-square)](#compatibility)
[![drop-in](https://img.shields.io/badge/pymupdf4llm%202.3-differential%20suite%20passing-3f6212?style=flat-square)](docs/COMPAT.md)
[![speed](https://img.shields.io/badge/one%20thread-106%C3%97%E2%80%93401%C3%97%20faster%20than%20pymupdf4llm-3f6212?style=flat-square)](#benchmarks)

[Quick start](#quick-start) · [Migrating from pymupdf4llm](#migrating-from-pymupdf4llm) ·
[Benchmarks](#benchmarks) · [Limits](#what-this-does-not-prove) · [FAQ](#questions-people-ask) · Website:
[leafmark.avarok.net](https://leafmark.avarok.net)

</div>

---

**Status.** Version 0.1.0: Python wheels on [PyPI](https://pypi.org/project/leafmark/), the Rust crate on
[crates.io](https://crates.io/crates/leafmark) and the WebAssembly package on
[npm](https://www.npmjs.com/package/@avarok/leafmark).

**What it is.** leafmark reads PDF files and turns them into Markdown or structured text: headings from font
sizes or the outline, bold, italic and monospace runs, lists, ruled tables as Markdown tables, multi-column
reading order, links, and per-page chunks with metadata and table of contents. Its Python API is
[pymupdf4llm](https://pypi.org/project/pymupdf4llm/)'s `to_markdown` and the text-extraction part of
[PyMuPDF](https://pypi.org/project/PyMuPDF/) (`open`, `Document`, `Page.get_text`, metadata, outline,
passwords), so existing code changes one import.

**Why it exists.** pymupdf4llm and PyMuPDF wrap MuPDF, which is AGPL-3.0: a service that ships them must
offer its own source under the AGPL or buy a commercial licence. They are also single-threaded per document
and build their Markdown in Python, one span at a time. leafmark is an independent implementation, written
from a behavioural specification and ISO 32000, under MIT OR Apache-2.0, in Rust that runs pages in
parallel and also compiles to `wasm32-unknown-unknown` for browsers and Node.

**How fast.** On one thread, leafmark converts the 15-document benchmark corpus to Markdown
**106×–401× faster** than pymupdf4llm 2.3's classic engine, and with all 16 cores
**125×–1,071× faster** (Apple M3 Max). The whole corpus (1,883 pages) takes
0.54 s on all cores and 1.42 s on one, against 292.5 s. `get_text` is faster than PyMuPDF
on every document too. Fidelity is in the same section: speed is never quoted without it.
Details in [Benchmarks](#benchmarks).

```sh
pip install leafmark          # Python 3.9+, wheels for Linux, macOS and Windows
cargo add leafmark            # Rust
npm install @avarok/leafmark  # browsers and Node (WebAssembly)
```

## Quick start

Python:

```python
import leafmark

md = leafmark.to_markdown("paper.pdf")                      # one Markdown string
chunks = leafmark.to_markdown("paper.pdf", page_chunks=True) # one dict per page
fast = leafmark.to_markdown("paper.pdf", threads=None)      # every core (the default)

with leafmark.open("paper.pdf") as doc:
    print(doc.page_count, doc.metadata["title"], doc.get_toc()[:3])
    words = doc[0].get_text("words")     # (x0, y0, x1, y1, word, block, line, word_no)
    spans = doc[0].get_text("dict")      # blocks → lines → spans, as PyMuPDF returns them
```

Command line (the crate's `cli` feature):

```sh
cargo install leafmark --features cli
leafmark paper.pdf -o paper.md --pages 1-10
```

Rust:

```rust
use std::sync::Arc;
use leafmark::{convert, exec::Sequential, markdown::Options, Document};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes: Arc<[u8]> = std::fs::read("paper.pdf")?.into();
    let doc = Document::from_bytes(bytes)?;
    let md = convert::to_markdown(&doc, &Options::default(), &Sequential)?;
    println!("{md}");
    Ok(())
}
```

JavaScript (Node or a bundler; the API is MuPDF.js's `Document` / `Page` / `StructuredText` subset plus `toMarkdown`):

```js
import { toMarkdown, Document } from "@avarok/leafmark";

const bytes = new Uint8Array(await (await fetch("paper.pdf")).arrayBuffer());
const md = toMarkdown(bytes);
const doc = Document.openDocument(bytes, "application/pdf");
const text = doc.loadPage(0).toStructuredText().asText();
```

## Migrating from pymupdf4llm

Change the import; no call changes:

```diff
- import pymupdf4llm
+ import leafmark as pymupdf4llm

  md = pymupdf4llm.to_markdown("input.pdf", pages=[0, 1, 2], page_chunks=False)
```

For PyMuPDF text extraction, the same applies (`import leafmark as pymupdf`, or `as fitz`), as long as the code
stays within the text surface. Code that opens a document with PyMuPDF and passes it to `to_markdown` keeps
working: any object with `tobytes()` is accepted.

What a caller can notice ([docs/COMPAT.md](docs/COMPAT.md) has one row per member):

| area | difference |
|---|---|
| engine | pymupdf4llm 2.3's default engine is a machine-learned layout model whose weights ship inside its AGPL wheel; leafmark reproduces the **classic** engine (`use_layout(False)`). `use_layout(True)` raises `NotImplementedError` with the reason |
| images | `write_images` / `embed_images` raise `NotImplementedError`: page rendering is planned ([design](docs/design/09-rendering.md)) |
| scope | text extraction only: no rendering (`get_pixmap`), editing, annotations, forms or non-PDF formats |
| output | Markdown is close to the classic engine's, not byte-identical: see [Fidelity](#fidelity) |
| threads | an extra keyword, `threads=` (`None` = every core, `1` = the calling thread); the output is identical for every value |

## Benchmarks

Each package is called the way its documentation shows, on a fixed public corpus of 15 PDFs, 1,883 pages:
ten arXiv papers (Transformer, BERT, ResNet, Adam, Bahdanau attention, ViT, LoRA, GPT-3, Llama 2, GPT-4)
and five standards (ISO 32000-1, NIST SP 800-53, SP 800-63B, FIPS 197, FIPS 203), listed with checksums in
[`bench/corpus.tsv`](bench/corpus.tsv). Method: [docs/design/06-bench.md](docs/design/06-bench.md).

<!-- bench:start (generated by scripts/bench-charts.mjs; do not edit) -->
Machine: Apple M3 Max, 16 cores, 64 GB, macOS-27.2-arm64-arm-64bit, Python 3.12.10, rustc 1.100.1 (20ddd0171 2026-11-25); 1-minute load 3.33–8.89 before the cells (the machine is shared). Versions: leafmark 0.1.0; pymupdf4llm-classic 2.3; pymupdf4llm 2.3; pdf_oxide 0.3.79; pymupdf 2.3. Each cell is the median of 5 fresh processes; each process warms up on a one-page PDF, then times one call over the whole document. "1 thread" is `threads=1`; pymupdf4llm and PyMuPDF are single-threaded. "÷ leafmark" is the other package's time divided by leafmark's (above 1× means leafmark is faster). Corpus: [bench/corpus.tsv](bench/corpus.tsv).

### PDF to Markdown, whole document

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/bench-to_markdown-dark.svg">
  <img src="assets/bench-to_markdown.svg" alt="PDF to Markdown, whole document: seconds per document for each contender, as in the table below" width="100%">
</picture>

| document | pages | leafmark, 1 thread | leafmark, 16 threads | pymupdf4llm (classic) | pymupdf4llm (default, layout) | pdf_oxide | pymupdf4llm classic ÷ leafmark (1 thread / 16 threads) | pymupdf4llm default ÷ leafmark (1 thread / 16 threads) | pdf_oxide ÷ leafmark (1 thread / 16 threads) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| attention | 15 | 16.1 ms | 7.9 ms | 1.71 s | 1.82 s | 97.0 ms | **106×** / 217× | **113×** / 232× | **6.0×** / 12× |
| bert | 16 | 11.7 ms | 5.1 ms | 2.58 s | 2.39 s | 116 ms | **221×** / 505× | **204×** / 467× | **9.9×** / 23× |
| resnet | 12 | 11.7 ms | 4.4 ms | 4.50 s | 2.55 s | 116 ms | **384×** / 1032× | **217×** / 585× | **9.9×** / 27× |
| adam | 15 | 13.9 ms | 8.8 ms | 5.56 s | 1.66 s | 142 ms | **401×** / 631× | **120×** / 189× | **10×** / 16× |
| bahdanau | 15 | 7.3 ms | 4.4 ms | 2.12 s | 1.68 s | 104 ms | **290×** / 479× | **230×** / 379× | **14×** / 24× |
| vit | 22 | 21.4 ms | 8.6 ms | 6.52 s | 2.82 s | 135 ms | **305×** / 761× | **132×** / 329× | **6.3×** / 16× |
| lora | 26 | 80.1 ms | 57.9 ms | 17.2 s | 15.8 s | 349 ms | **215×** / 297× | **197×** / 272× | **4.4×** / 6.0× |
| gpt3 | 75 | 22.6 ms | 8.2 ms | 7.56 s | 12.4 s | 316 ms | **334×** / 923× | **546×** / 1509× | **14×** / 39× |
| llama2 | 77 | 184 ms | 137 ms | 23.2 s | 15.9 s | 540 ms | **126×** / 169× | **87×** / 116× | **2.9×** / 3.9× |
| gpt4 | 100 | 34.1 ms | 8.7 ms | 9.26 s | 9.49 s | 354 ms | **272×** / 1071× | **278×** / 1097× | **10×** / 41× |
| fips197 | 46 | 32.9 ms | 12.8 ms | 6.18 s | 4.33 s | 216 ms | **188×** / 483× | **131×** / 338× | **6.6×** / 17× |
| fips203 | 56 | 39.8 ms | 33.8 ms | 4.24 s | 4.44 s | 468 ms | **106×** / 125× | **112×** / 131× | **12×** / 14× |
| sp800-63b | 80 | 32.9 ms | 8.6 ms | 7.47 s | 6.58 s | 217 ms | **227×** / 873× | **200×** / 769× | **6.6×** / 25× |
| sp800-53 | 492 | 268 ms | 83.7 ms | 81.9 s | 55.3 s | 2.29 s | **305×** / 978× | **206×** / 661× | **8.5×** / 27× |
| iso32000 | 756 | 642 ms | 151 ms | 112.6 s | 75.1 s | 3.67 s | **175×** / 748× | **117×** / 499× | **5.7×** / 24× |

### get_text("text") on every page

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/bench-get_text_text-dark.svg">
  <img src="assets/bench-get_text_text.svg" alt="get_text("text") on every page: seconds per document for each contender, as in the table below" width="100%">
</picture>

| document | pages | leafmark, 1 thread | leafmark, 16 threads | PyMuPDF | pdf_oxide | PyMuPDF ÷ leafmark (1 thread / 16 threads) | pdf_oxide ÷ leafmark (1 thread / 16 threads) |
|---|---:|---:|---:|---:|---:|---:|---:|
| attention | 15 | 16.6 ms | 6.8 ms | 72.1 ms | 76.9 ms | **4.4×** / 11× | **4.6×** / 11× |
| bert | 16 | 7.4 ms | 2.4 ms | 65.2 ms | 99.5 ms | **8.8×** / 27× | **13×** / 41× |
| resnet | 12 | 7.5 ms | 2.3 ms | 85.6 ms | 91.6 ms | **11×** / 37× | **12×** / 40× |
| adam | 15 | 6.6 ms | 3.4 ms | 48.9 ms | 115 ms | **7.4×** / 15× | **17×** / 34× |
| bahdanau | 15 | 4.7 ms | 2.0 ms | 51.1 ms | 72.9 ms | **11×** / 25× | **16×** / 36× |
| vit | 22 | 15.4 ms | 6.4 ms | 91.0 ms | 98.3 ms | **5.9×** / 14× | **6.4×** / 15× |
| lora | 26 | 31.1 ms | 19.9 ms | 147 ms | 264 ms | **4.7×** / 7.4× | **8.5×** / 13× |
| gpt3 | 75 | 15.2 ms | 4.9 ms | 213 ms | 226 ms | **14×** / 43× | **15×** / 46× |
| llama2 | 77 | 151 ms | 111 ms | 477 ms | 399 ms | **3.2×** / 4.3× | **2.7×** / 3.6× |
| gpt4 | 100 | 26.2 ms | 6.3 ms | 262 ms | 248 ms | **10×** / 42× | **9.5×** / 40× |
| fips197 | 46 | 25.2 ms | 7.4 ms | 118 ms | 103 ms | **4.7×** / 16× | **4.1×** / 14× |
| fips203 | 56 | 23.5 ms | 6.8 ms | 152 ms | 202 ms | **6.5×** / 22× | **8.6×** / 30× |
| sp800-63b | 80 | 28.6 ms | 7.0 ms | 201 ms | 116 ms | **7.1×** / 29× | **4.1×** / 17× |
| sp800-53 | 492 | 224 ms | 59.0 ms | 1.67 s | 868 ms | **7.4×** / 28× | **3.9×** / 15× |
| iso32000 | 756 | 238 ms | 42.4 ms | 2.04 s | 1.29 s | **8.5×** / 48× | **5.4×** / 30× |

### get_text("dict") on every page

| document | pages | leafmark, 1 thread | leafmark, 16 threads | PyMuPDF | PyMuPDF ÷ leafmark (1 thread / 16 threads) |
|---|---:|---:|---:|---:|---:|
| attention | 15 | 33.4 ms | 25.6 ms | 250 ms | **7.5×** / 9.8× |
| bert | 16 | 62.9 ms | 58.8 ms | 234 ms | **3.7×** / 4.0× |
| resnet | 12 | 53.4 ms | 48.8 ms | 223 ms | **4.2×** / 4.6× |
| adam | 15 | 46.9 ms | 42.2 ms | 150 ms | **3.2×** / 3.6× |
| bahdanau | 15 | 39.5 ms | 38.6 ms | 161 ms | **4.1×** / 4.2× |
| vit | 22 | 61.1 ms | 52.6 ms | 444 ms | **7.3×** / 8.4× |
| lora | 26 | 99.4 ms | 87.6 ms | 333 ms | **3.4×** / 3.8× |
| gpt3 | 75 | 156 ms | 144 ms | 2.84 s | **18×** / 20× |
| llama2 | 77 | 243 ms | 205 ms | 2.80 s | **12×** / 14× |
| gpt4 | 100 | 300 ms | 262 ms | 1.20 s | **4.0×** / 4.6× |
| fips197 | 46 | 95.8 ms | 82.2 ms | 288 ms | **3.0×** / 3.5× |
| fips203 | 56 | 216 ms | 196 ms | 523 ms | **2.4×** / 2.7× |
| sp800-63b | 80 | 68.7 ms | 46.3 ms | 575 ms | **8.4×** / 12× |
| sp800-53 | 492 | 621 ms | 467 ms | 5.40 s | **8.7×** / 12× |
| iso32000 | 756 | 809 ms | 611 ms | 5.78 s | **7.1×** / 9.5× |

### Fidelity

Speed means nothing without the same output. Each row is the mean over the corpus of [bench/scripts/fidelity.py](bench/scripts/fidelity.py) run on that package's Markdown against pymupdf4llm's classic engine (1.000 is identical). pymupdf4llm's own default (layout) engine is in the table for scale: the two engines that ship in pymupdf4llm differ from each other more than leafmark differs from the classic one.

| Markdown compared with pymupdf4llm classic | characters | reading order | headings P | headings R | lists P | lists R | table cells F1 |
|---|---:|---:|---:|---:|---:|---:|---:|
| leafmark | 0.940 | 0.948 | 0.949 | 0.968 | 0.834 | 0.804 | 0.722 |
| pymupdf4llm default | 0.879 | 0.859 | 0.009 | 0.085 | 0.086 | 0.234 | 0.234 |
| pdf_oxide | 0.852 | 0.834 | 0.092 | 0.444 | 0.149 | 0.187 | 0.243 |

Every workload and contender: [docs/BENCHMARKS.md](docs/BENCHMARKS.md). Raw data: [`bench/results/v0.1.0.jsonl`](bench/results/v0.1.0.jsonl). Method: [docs/design/06-bench.md](docs/design/06-bench.md).
<!-- bench:end -->

## How it compares

| | leafmark | pymupdf4llm / PyMuPDF | pdf_oxide | pypdf / pdfplumber |
|---|---|---|---|---|
| licence | MIT OR Apache-2.0 | AGPL-3.0 or commercial | MIT OR Apache-2.0 | BSD-3 / MIT |
| written in | Rust | C (MuPDF) + Python | Rust | Python |
| pymupdf4llm-compatible Markdown | yes (classic engine) | yes | no (its own format) | no Markdown |
| PyMuPDF `get_text` shapes | text, words, blocks, dict, rawdict | all | no | no |
| parallel pages | yes | no | no | no |
| WebAssembly | yes | MuPDF.js (AGPL) | no | no |

pdf_oxide is the fastest other permissive extractor measured here; it writes its own Markdown, which is why its
fidelity row is low. It is the right choice if you do not need pymupdf4llm's output.

## What this does not prove

- **One machine.** Every number comes from one Apple M3 Max shared with other work; the load is recorded per
  cell in the JSON lines. Other CPUs, especially with fewer cores, will see smaller multi-thread gains.
- **One corpus.** 15 born-digital PDFs, mostly papers and standards. Scanned PDFs (no text layer), forms,
  heavily designed brochures and right-to-left scripts are not in it.
- **Classic engine only.** pymupdf4llm's default layout model detects figures, tables and reading order with a
  neural network; leafmark is compared with the classic engine, because a trained model's output cannot be
  reproduced from its behaviour. The layout engine's own numbers are in the tables for scale.
- **Fidelity is not identity.** The table above is a mean; some documents score lower, mostly where pymupdf4llm
  drops text inside vector figures. [docs/design/11-markdown.md](docs/design/11-markdown.md) lists every known
  difference.
- **Whole-document time from Python.** Each cell includes opening the file and building the Python result, in a
  fresh process after a one-page warm-up. Library-only Rust timings are lower.

## Compatibility

- Python 3.9 and newer (one abi3 wheel per platform: Linux x86_64 and aarch64, musllinux, macOS x86_64 and arm64,
  Windows x64).
- Rust 1.92 and newer; the core builds without `std` (`default-features = false`, `alloc` only).
- WebAssembly: `wasm32-unknown-unknown`, packaged for Node, bundlers and the web.
- Behaviour follows pymupdf4llm 2.3 and PyMuPDF 2.3 (MuPDF 1.28). Differential tests run both against
  leafmark in CI; [docs/COMPAT.md](docs/COMPAT.md) lists every member, its status and the differences.
- Encrypted PDFs: RC4 and AES-128/256 (revisions 2 to 6), user and owner passwords.
- Fonts: Type 1, TrueType, CFF and Type 3, ToUnicode CMaps, the standard 14 metrics (Adobe AFM files).

## How it works

1. **Parse** with [hayro-syntax](https://crates.io/crates/hayro-syntax): cross-reference tables and streams,
   object streams, filters and decryption, read lazily from one shared buffer.
2. **Interpret** each page's content stream with a zero-copy lexer: text state, fonts (via
   [read-fonts](https://crates.io/crates/read-fonts)), glyph widths and Unicode mapping, plus the vector paths
   that table detection needs. Fonts are parsed once per document and shared across threads.
3. **Group** characters into spans, lines and blocks the way PyMuPDF's structured text does, which gives
   `get_text` its shapes.
4. **Write Markdown**: header levels from font-size statistics or the outline, inline styles, list markers,
   table detection from ruling lines, column boxes for reading order, then one Markdown string or one chunk per
   page.

Pages are independent from step 2 on, so they run on a [rayon](https://crates.io/crates/rayon) pool behind an
`Executor` trait (sequential on one thread, or on wasm). Design notes: [docs/DESIGN.md](docs/DESIGN.md).

## Questions people ask

**Is it really a drop-in for pymupdf4llm?** For `to_markdown` with the classic engine, yes: same names,
parameters, defaults, `page_chunks` keys and errors, checked by differential tests against the real package. The
Markdown text itself is close but not identical; see [Fidelity](#fidelity).

**Why not match the default layout engine?** It is a trained neural network shipped as weights inside the AGPL
wheel. Reproducing its decisions would mean reproducing the model, which a clean-room implementation cannot do.

**Can I use it in a closed-source product or a SaaS?** Yes. MIT OR Apache-2.0 allow both. leafmark contains no
MuPDF code: it was written from public documentation, ISO 32000 and black-box runs; [NOTICE](NOTICE) records
how.

**Does it do OCR?** No. A PDF without a text layer yields no text, as with pymupdf4llm without OCR.

**Does it render pages to images?** Not yet. Rendering is the next phase ([plan](docs/design/09-rendering.md)).

**Does `threads=` change the output?** No. Pages are converted independently and joined in order; tests check
that every thread count gives the same bytes.

**Does it work in the browser?** Yes: `@avarok/leafmark` is the same Rust compiled to WebAssembly (about 340 KB
gzipped), with no server round-trip.

## Contributing

Issues and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). Reports of a PDF whose Markdown
differs from pymupdf4llm's classic output are especially useful: attach the file (or a link) and the call.
Security issues: [SECURITY.md](SECURITY.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your
option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in leafmark by you,
as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or
conditions. See [NOTICE](NOTICE) for how it was written.

---
Enjoy superior, free, open-source, non-GPL licensed software? Consider following Thomas Braun
([GitHub](https://github.com/tbraun96) ◆ [thomaspbraun.com](https://thomaspbraun.com) ◆ [LinkedIn](https://linkedin.com/in/tpbraun) ◆ [Medium Blog](https://blog.thomaspbraun.com/)).
Here's a list of more software: [heic-rs](https://heic-rs.avarok.net) (HEIC codec) ◆ [vortex](https://vortex.avarok.net) (worker pool) ◆ [perennial](https://perennial.avarok.net) (persistent collections) ◆ [glance](https://glance.avarok.net) (accessibility checker) ◆ [heapdex](https://heapdex.avarok.net) (indexed priority queue) ◆ [swath](https://swath.avarok.net) (image processing) ◆ [zstd-rs](https://github.com/Avarok-Cybersecurity/zstd-rs) (Zstandard codec) ◆ [rsadb](https://github.com/tbraun96/rsadb) (Android Debug Bridge client)
