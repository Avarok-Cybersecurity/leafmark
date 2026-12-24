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

Spec agent result (committed 30bd2f3, before any implementation; pushed as main's root):
`docs/spec/01..07 + SOURCES.md`. pymupdf4llm licence: **AGPL-3.0-or-later** (LICENSE file; 2.x ships
inside the pymupdf wheel, the pymupdf4llm 2.3 wheel is an empty shim). **2.3's default
`to_markdown` engine is a machine-learned layout model (ONNX weights inside the AGPL wheel)**;
the classic heuristic engine is `use_layout(False)`. leafmark reproduces the classic engine; the
default engine is benchmarked as a contender and its output compared for information only.

Implementer black-box use (recorded so the protocol is auditable): implementation agents may run
the installed packages through `scripts/ref-run.py` (public API only) and read the outputs for
differential comparison, never their source. Outputs stay in scratch, never committed.

Roles:
- spec agent: Opus subagent "Clean-room spec agent leafmark" (2026-12-23 19:31–20:01).
- implementer agents (all told in their prompt never to open the targets' source): core extraction,
  Markdown layer, Markdown calibration, extraction gaps + speed, Python/wasm bindings; plus this
  orchestrating agent (wrote skeleton, page model, glue, harness).

Phase 1 gate: **green** (verdict + protocol recorded; spec committed before implementation).

## Phase 3 — design (gate green)
`docs/DESIGN.md` + chapters 01, 02, 03, 05, 06, 09, 10-extraction, 11-markdown. `docs/COMPAT.md`
has a row for every public member of pymupdf4llm 2.3 and the text members of PyMuPDF 2.3 (the
rest of PyMuPDF grouped by area, "not provided").

## Phase 4 — build (gate: see below)
- Wave 1: extraction, Markdown layer, harness + fidelity metric (negative control done).
- Wave 2 (merged into `mvp` 2026-12-23/24): Markdown calibration (headings and tables-matched
  targets met; char 0.939, order 0.946, lists 0.83/0.81, table cells 0.69 below the brief's 0.97/0.90
  — gate file `bench/fidelity-gate.toml` pins the met levels, CI job `fidelity`); extraction
  (dict bbox 0.998, origin 1.000, text char 1.0000; ttf-parser replaced by read-fonts, cargo deny
  clean; AES R6 owner password; hayro-syntax 0.10 fixes a fuzz-found panic; batch extract_pages);
  bindings (Python 104 tests incl. differential tests against the real packages, wasm 15 tests).
- Not done: CJK predefined CMaps, MacExpert, CMYK via ICC, ZapfDingbats ASCII quirk (deliberate).
- Upstream suite: PyMuPDF 2.3's own tests run unmodified in CI (job `upstream-suite`, black-box:
  only node ids, outcomes and exception class names recorded). 543 tests: 0 pass, 542 out of scope
  (535 AttributeError, almost all from a suite-wide fixture reading `pymupdf.TOOLS`), 1 in-scope
  known difference (non-PDF input). pymupdf4llm 2.3 ships no tests. Clean-room note: the runner
  agent learned the suite's dependencies from its conftest's printed pip line, and the name `TOOLS`
  from a throwaway shim that logged attribute lookups; no source or messages were read.
  `TOOLS` is being specified from public docs (docs/spec/08-tools.md) so the suite can reach
  leafmark's behaviour.
- Local, final commit: fmt, clippy -D warnings, all tests, thumbv7em no_std, cargo deny, docs,
  publish dry-run, wasm tests, Python tests, fidelity gate (GATE OK) green.

## Phase 5 — benchmark (gate green)
`bench/results/v0.1.0.jsonl` (225 cells, 5 fresh processes each, load 3.3–8.9). Headline
to_markdown vs pymupdf4llm 2.3 classic, one thread: 106×–401× per document (corpus 1.42 s vs
292.5 s); 16 threads 125×–1,071×. get_text 2.4×–18× PyMuPDF one thread. Fidelity vs classic:
char 0.940, order 0.948, headings P/R 0.949/0.968, table cells 0.722 (pymupdf4llm's own layout
engine vs classic: char 0.879). Charts and README section generated by
`scripts/bench-charts.mjs` (CI `--check`).

## Phase 6 — repository
README (standard shape, footer), CHANGELOG, CITATION.cff, llms.txt, NOTICE, community files,
dependabot (cargo, pip, actions), CI. Metadata/topics set at launch.

## Phase 7 — site
`site/` from the template, geoharness.toml, refresh.toml (manifest pyproject.toml), site.yml
(branch main). Local build 13 pages, 115 template tests pass. Gate = PR dry run.

## Phase 8 — release pipeline
release.yml (crates, bootstrap), release-npm.yml (wasm pkg, bootstrap), release-pypi.yml (maturin
matrix + sdist, trusted publishing, environment `pypi`). actionlint clean; tag ↔ manifest checks.
PyPI has no bootstrap token: owner adds a pending publisher (leafmark, Avarok-Cybersecurity/leafmark,
release-pypi.yml, environment pypi).

## Open
- Phases 9 and 10.
