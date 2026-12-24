# 5. Benchmark method

- **Contenders.** pymupdf4llm 2.3 and PyMuPDF 2.3 (the targets); pdf_oxide 0.3.79 (MIT OR
  Apache-2.0, Rust with Python bindings) and pypdf 7.4.2 (BSD-3-Clause) as alternatives for
  plain text; versions recorded in every result line.
- **Corpus.** Fixed: `bench/corpus.tsv` (10 arXiv papers, 5 long public reports incl. ISO
  32000-1; 1,883 pages, 68 MB), fetched by `scripts/fetch-corpus.sh`, checked against
  `bench/corpus.sha256`, never committed, deleted after runs (`rm -rf corpus/`).
- **Workloads.** (1) `to_markdown` whole document — headline; (2) `get_text("text")` all pages;
  (3) `get_text("dict")` all pages; (4) `get_text("words")` all pages; (5) open + page count +
  metadata + TOC. Each at threads=1 and threads=all, reported separately.
- **Harness.** `bench/run.py`: one fresh Python process per cell (cold), a warm-up call, then
  the median of 5 timed runs; records CPU, cores, RAM, OS, Python, rustc, package versions,
  `uptime` load before the cell. Raw lines in `bench/results/<date>.jsonl`.
- **Fidelity with speed.** Each `to_markdown` line carries the fidelity metrics of that document
  against pymupdf4llm's output from the same run.
- **Charts.** `scripts/bench-charts.mjs` renders light and dark SVGs into `assets/` and the README
  table from the JSONL; CI reruns it and fails on a diff.
- **Load rule.** No benchmark while builds run on the machine; the load is recorded per cell.
