# SOURCES — provenance of the leafmark clean-room specification

Spec written 2026-12-23 by the spec agent (dirty side) under the clean-room procedure §2.
No implementation source of PyMuPDF, pymupdf4llm or MuPDF was opened: no `.py`/`.c`/`.h` file
contents, no `inspect.getsource`, no source pages or tarballs. File *names* were seen only in the
wheels' `RECORD` manifests (packaging metadata); C headers listed there were not opened.
Tracebacks printed by the reference packages during black-box runs show file names and one line
of their code; those lines were not used for any rule in this spec.

## 1. Installed reference packages (`~/avarok/leafmark/.venv-ref`, Python 3.12.10, macOS arm64)

| Package | Version | Licence (as stated) |
|---|---|---|
| pymupdf | 2.3 (MuPDF 1.28.7) | METADATA `License: Dual Licensed - GNU AFFERO GPL 3.0 or Artifex Commercial License`; wheel ships `COPYING` and `licenses/GNU_AFFERO_GPL_3.0.txt` |
| pymupdf4llm | 2.3 | METADATA has no licence field (empty shim package; code ships inside pymupdf) — see §4 |
| pymupdf_layout | 2.3 | empty shim; code inside pymupdf |
| onnxruntime | 1.32.0 | (dependency) |
| numpy 2.5.5, networkx 3.7, tabulate 0.10.0 | | (dependencies) |
| pdf_oxide 0.3.79, pypdf 7.4.2, pdfplumber 0.11.11 | | installed, not used for this spec |

## 2. Documents read (all accessed 2026-12-23)

| URL | Version/date | Used for |
|---|---|---|
| https://pymupdf.readthedocs.io/en/latest/pymupdf4llm/api.html | "covers versions up to 2.3" | 01 (functions, IdentifyHeaders/TocHeaders, get_key_values, LlamaMarkdownReader) |
| https://pymupdf.readthedocs.io/en/latest/classes/document/conversion.html | ≤2.3 | 01 (to_markdown/to_json/to_text/to_chunks parameters, page_chunks keys) |
| https://pymupdf.readthedocs.io/en/latest/document.html | ≤2.3 | 01 (method list) |
| https://pymupdf.readthedocs.io/en/latest/pymupdf4llm/index.html | ≤2.3 | 01, 06 |
| https://pymupdf.readthedocs.io/en/latest/app1.html | ≤2.3 | 03 (default flags table, dict structure), 06 (relative speeds) |
| https://pymupdf.readthedocs.io/en/latest/recipes-multiprocessing.html | ≤2.3 | 03 §9, 06 (thread-safety statement) |
| https://pymupdf.readthedocs.io/en/latest/about.html | ≤2.3 | 06 (benchmarks, licensing) |
| https://pymupdf.readthedocs.io/en/latest/changes.html | entries 2.0 (2026-10-19) … 2.3 (2026-12-18), first 100k chars | 01, 06 |
| https://raw.githubusercontent.com/pymupdf/pymupdf4llm/main/LICENSE | main branch | §4 licence verdict (licence file, not source) |
| https://registry.npmjs.org/mupdf/latest | 1.28.6 | 04 |
| https://unpkg.com/mupdf/?meta, https://unpkg.com/mupdf@1.28.6/dist/mupdf.d.ts | 1.28.6 (type declarations only) | 04 |
| https://mupdf.readthedocs.io/en/latest/ + reference/common/{stext-options,search-options,option-strings}.html + reference/javascript/types/{Document,Page,StructuredText,StructuredTextWalker,OutlineItem,PDFDocument}.html | docs 1.28.7 | 04 |
| https://crates.io/api/v1/crates/mupdf ; https://docs.rs/mupdf/0.8.0/mupdf/ (document, page, outline, link, destination, text_page, font, rect, point, quad signature pages; no `src/` pages) | 0.8.0 (2026-06-22) | 04 |
| https://github.com/adobe-type-tools/agl-aglfn | repo page | 07 §5 (BSD-3-Clause) |
| https://github.com/adobe-type-tools/cmap-resources | repo page | 07 §6 (BSD-3-Clause) |
| https://github.com/adobe-type-tools/mapping-resources-pdf | repo page | 07 §6 (BSD-3-Clause) |
| ISO 32000-1:2008 (Adobe's free copy, corpus file `corpus/iso32000.pdf`) | 2008, Adobe copyright | 07 (section numbers via its outline; §7.9.4, §9.6.2.2, §9.10, Annex D notes and Foreword patent statement read as text) |
| ISO 32000-2 §7.6.4.3 (Algorithms 2.A/2.B) / Adobe Supplement to ISO 32000 (Extension Level 3/8) | from the agent's knowledge of the published standard; not re-read | 07 §13 R5/R6 — implementer should verify against the standard text |
| Adobe Glyph List Specification, Adobe TN #5004 (AFM), TN #5014 (CMap) | published specs (knowledge) | 07 §5, §7 |
| https://pymupdf.readthedocs.io/en/latest/tools.html | ≤2.3 | 08 (Tools members, documented defaults and behaviour) |
| https://pymupdf.readthedocs.io/en/latest/changes.html (full page, all three parts) | 1.16.0 … 2.3 | 08 (history of the warnings buffer, display defaults, glyph/subset/quad switches) |

The npm/crate research was done by a helper agent under the same rules (only `.d.ts`,
readthedocs and docs.rs signature pages); its notes are in the session scratchpad, not in the repo.

## 3. Commands run (summary; scripts in `.spec-scratch/`, gitignored)

All with `~/avarok/leafmark/.venv-ref/bin/python -I` (isolated mode), single process.

| Script | What it did |
|---|---|
| `api1.py`, `api2.py`, `api3.py` | `dir()`, `inspect.signature`, `__doc__` of `pymupdf4llm`, its helper modules and `pymupdf.Document/Page` conversion methods |
| `m1.py`, `m2.py` | layout vs classic on attention.pdf p1–2; where "Document parser messages" go; behaviour with `onnxruntime`/`networkx` imports blocked via `sys.modules` |
| `gen1.py`–`gen12.py`, `mixh.py`, `hgap.py` | generated probe PDFs with PyMuPDF's writing API (headings, styles, lists, tables, images, links, columns, rotation, gaps, indentation, bullets, sub/superscripts, combined styles, mixed-size lines, header gaps) and ran classic/layout `to_markdown`; gap-threshold scans |
| `run.py`, `dictdump.py`, `probe_misc.py`, `p2.py`, `lay.py` | to_markdown in both modes over probes; `get_text("dict")` dumps; page_chunks keys; image/table/separator/margins/hdr_info/fontsize_limit/ignore_code/table_output/table_strategy options; layout page_chunks, to_text, to_json, header/footer |
| `api_pm.py`, `api_pm2.py`, `api_enc.py` | open() errors and messages, TEXT_* constants, metadata/toc/indexing/close; encryption (AES-256, AES-128, RC4-128, RC4-40; user/owner passwords) |
| `api_gt.py`–`api_gt4.py` | TEXTFLAGS defaults, get_text option outputs (text/blocks/words/dict/rawdict/json/html/xhtml/xml), clip semantics, sort, flag effects, base-14 ascender/descender, CropBox coordinate origin, colour encoding |
| `rawpdf.py` (own minimal PDF writer), `edge_gen.py`, `edge_gen2.py`, `edge_space*.py`, `edge_ws.py`, `edge_vert.py`, `zero.py`, `edge_eval.py` | raw-byte edge-case PDFs (ligatures, soft hyphen, Type 3, odd glyph names, Tz/Ts/Tc/Tw/Tm, render modes, CropBox/clip, fake bold, Form XObject, ActualText, encodings, inheritance, broken xref, zero pages, Identity-H with/without ToUnicode, RTL, zero-width, annotations, vertical) and space/line/block thresholds |
| `corp.py` | classic and layout to_markdown with `write_images` on attention p3+p9, iso32000 p21–22, sp800-63b p15 |
| `timing.py` | one timing run on attention, sp800-63b, gpt3 (06) |
| `tools1.py`–`tools10.py` (data in `.spec-scratch/tools/`) | 08: `TOOLS` member list, `inspect.signature`, `__doc__` one-liners, `inspect.getattr_static` kinds; message buffer and display switches on attention.pdf and generated broken PDFs (bad startxref, garbage stream, bad Flate, unknown operators, missing XObject/font, unterminated string, 40 repeats, 3000 opens); stdout/stderr and `set_messages(path=)` capture; glyph-height/subset/quad switches in fresh processes; gen_id, store, aa level, annot stem |
| ad-hoc `-c` snippets | psutil child-process/thread count in layout mode; ISO 32000 outline search and page text for §7.9.4, §9.6.2.2, §9.10, Annex D, Foreword |

The full corpus was **not** run through to_markdown (three documents for timing only).
Scratch data ≈ 47 MB.

## 4. Licence of pymupdf4llm — verdict

- The upstream repository's `LICENSE` file (github.com/pymupdf/pymupdf4llm, main) is the
  unmodified **GNU Affero General Public License, version 3** text.
- The module docstring of `pymupdf4llm.helpers.pymupdf_rag` (read via `__doc__`) states: Copyright
  (C) 2024-2025 Artifex Software, Inc.; free software under the GNU AGPL "either version 3 of the
  License, or (at your option) any later version"; alternative (commercial) licensing from Artifex.
  Other helper docstrings say "License GNU Affero GPL 3.0".
- In 2.x the code ships inside the `pymupdf` wheel, whose metadata says "Dual Licensed - GNU AFFERO
  GPL 3.0 or Artifex Commercial License".

**SPDX verdict: `AGPL-3.0-or-later` (open-source option; Artifex commercial licence as the
alternative).** Strong copyleft → full clean room is required, as REFRESH.md assumed. npm `mupdf`
(`AGPL-3.0-or-later`) and crate `mupdf` (`AGPL-3.0`) are likewise copyleft: naming references only.
