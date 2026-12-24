# 06 — Performance and threading: claims and black-box timings

## 1. Published claims (paraphrased)

| Source | Claim |
|---|---|
| PyMuPDF docs, "About" (covers ≤2.3) | Described as "high-performance". Benchmark over a fixed suite of 8 PDFs / 7,031 pages: plain-text extraction PyMuPDF 8.01 s vs XPDF 27.42 s, PyPDF2 101.64 s, PDFMiner 227.27 s; copying 3.05 s vs PDFrw 10.54 s, PikePDF 33.57 s, PyPDF2 494.04 s; rendering 367.04 s vs XPDF 646 s, PDF2JPG 851.52 s. No pypdf, pdfplumber (speed) or pdf_oxide figures. |
| PyMuPDF docs, Appendix 1 (text extraction) | Relative cost of `get_text` options with images present / without: TEXT 1.00/1.00, BLOCKS 1.00/1.00, WORDS 1.02/1.02, XML 2.72/2.72, XHTML 3.32/1.00, HTML 3.54/1.01, DICT 3.93/1.04, RAWDICT 4.50/1.68. Images dominate cost; excluding them makes most modes about as fast as TEXT. |
| PyMuPDF docs, "Multiprocessing" recipe | **PyMuPDF does not support running on multiple threads**; trying may give wrong results or crash the interpreter. Use `multiprocessing`: split the page range per CPU, each worker opens the file by name (Document objects cannot be pickled), no shared state; the recipe claims ≥2× (≈100 %+) speed-up over sequential processing. |
| pymupdf4llm docs | "layout analysis without needing a GPU"; no speed numbers. `convert_batch(..., workers=None, ...)` provides multi-process batch conversion. |
| PyMuPDF 2.1 changelog | layout initialised lazily (it previously added CPU/thread overhead in spawned workers at import). |
| Layout mode (observed) | uses one child process and ~25 threads (onnxruntime) during a call. |

## 2. Black-box timings (this machine)

Machine: Apple M3 Max, 16 cores, macOS. **Heavily loaded**: `uptime` load averages at start
38.88 / 19.54 / 14.14, at end 33.00 / 21.72 / 15.32 (other agents running). Single process,
one run each, wall time via `time.perf_counter`, document reopened per measurement, pymupdf 2.3.
Treat as indicative only; repeat on an idle machine for the published benchmark.

| Document | Pages | `get_text("text")` all pages | `get_text("words")` | `get_text("dict")` | `to_markdown` classic | `to_markdown` layout (default) | Markdown chars classic / layout |
|---|---|---|---|---|---|---|---|
| attention.pdf | 15 | 0.069 s (4.6 ms/p) | 0.080 s | 0.359 s | 1.969 s (131 ms/p) | 3.836 s (256 ms/p) | 41,704 / 43,024 |
| sp800-63b.pdf | 80 | 0.342 s (4.3 ms/p) | 0.385 s | 0.622 s | 11.907 s (149 ms/p) | 11.645 s (146 ms/p) | 206,321 / 204,342 |
| gpt3.pdf | 75 | 0.122 s (1.6 ms/p) | 0.182 s | 2.330 s | 7.884 s (105 ms/p) | 13.281 s (177 ms/p) | 254,937 / 252,131 |

Earlier recon (REFRESH.md, load 8.9): `to_markdown` 0.10–0.17 s/page, `get_text("text")`
1.7–3 ms/page, `get_text("dict")` 6–30 ms/page.

Observations:

- `to_markdown` (either engine) costs **28–110×** a plain `get_text("text")` of the same pages, and
  3–20× a `get_text("dict")`. The classic engine's documented inputs (styled span dicts, the table
  finder, vector-graphics clustering for the `graphics` key, a whole-document font-size scan for
  headers) are all more expensive than plain extraction.
- The classic engine performs a **whole-document pre-pass** (header-size statistics) even when
  `pages=` selects a subset (verified: 02 A1.1) — reproduce semantics, not necessarily the cost (cache it).
- Neither engine parallelises pages inside one call (the Layout engine's worker process serves the
  model, not page parallelism).

## 3. Implications for leafmark (non-normative)

- Thread-safe `Document` (shareable read-only across threads) and page-parallel `to_markdown` are
  legitimate differentiators; PyMuPDF explicitly cannot do threads.
- The header pre-pass needs only span sizes and character counts: a fast path that skips
  everything but text-showing operators and font loading suffices.
- Benchmark protocol for the release: idle machine, ≥5 runs, median, same corpus files, report
  per-page times for `get_text("text")`, `get_text("dict")`, `to_markdown` classic, and leafmark
  single-threaded and N-threaded.
