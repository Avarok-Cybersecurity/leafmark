# 01 — `pymupdf4llm` 2.3 public API

All facts here come from installed-package metadata, `help()`/`__doc__`/`inspect.signature`
output, the public documentation (pymupdf.readthedocs.io, "covers versions up to 2.3"), and
black-box runs (scripts summarised in SOURCES.md). No implementation source was read.

## 1. Packaging facts that shape the API

| Fact | Observation |
|---|---|
| `pymupdf4llm` 2.3 wheel | An **empty shim**. Its METADATA says the 4llm code now lives inside the `pymupdf` 2.x wheel; it only depends on `pymupdf==2.3` and `pymupdf_layout==2.3`. |
| `pymupdf_layout` 2.3 wheel | Also an empty shim; the layout code now lives inside `pymupdf` 2.x (`pymupdf.layout`). |
| `pymupdf` 2.3 hard dependencies | `networkx`, `numpy`, `onnxruntime`, `pyyaml`, `psutil`, `tabulate`, plus the two shims. So the ONNX layout model is always installed with a normal `pip install pymupdf`. |
| Import name | `import pymupdf4llm` still works (it is a package inside the pymupdf wheel). `pymupdf4llm.version` = `"2.3"`, `pymupdf4llm.VERSION`/`version_tuple` also exist. |
| Document methods | `pymupdf.Document.to_markdown/to_json/to_text/to_chunks` exist (new in 2.0) and accept the same keywords as the module-level functions. |
| Changelog | 2.0 (2026-10-19): PyMuPDF bundles Layout and 4LLM; "layout analysis is on by default". 2.1: lazy initialisation of layout. 2.2: `get_text` raises on unknown options. 2.3 (2026-12-18): `invisible_text`, `use_chart`, improved `get_text(sort=True)`; based on MuPDF 1.28.7. |

## 2. Two engines: Layout (default) and classic ("legacy")

| Item | Behaviour (black-box) |
|---|---|
| Default | **Layout mode**. `pymupdf4llm._use_layout` is `True` after import. |
| What Layout mode is | A machine-learned page-layout analyser (ONNX models shipped inside the pymupdf wheel, run through onnxruntime; observed: one child process and ~25 threads during a call) that classifies page regions into box classes (`text`, `title`, `section-header`, `list-item`, `table`, `picture`, `caption`, `footnote`, `formula`, `page-header`, `page-footer`) and then renders each box to Markdown. Not reproducible without the (AGPL) model weights. |
| Select classic | `pymupdf4llm.use_layout(False)` (process-global switch; it also changes `Document.to_markdown`). `use_layout(True)` switches back. |
| Classic engine entry point | `pymupdf4llm.helpers.pymupdf_rag.to_markdown` (signature below). Heuristic: MuPDF text dicts + font-size header detection + MuPDF table finder + vector-graphics clustering. |
| Classic-only functions | `to_text`, `to_json`, `to_chunks` raise `NotImplementedError("Function 'to_text' is only available in PyMuPDF-Layout mode")` (same text with the function name) when classic is selected. |
| "Document parser messages" | In Layout mode every call prints to the process stdout (not stderr, not in the return value) a block `=== Document parser messages ===` followed by `Warning: RapidOCR is missing. Install for much improved OCR results.` when the optional `rapidocr` package is absent. Classic mode prints nothing. The message is not suppressible by `contextlib.redirect_stdout` on the first call (it is written below the Python level). |
| Without onnxruntime | Blocking the `onnxruntime` import (`sys.modules['onnxruntime']=None`) lets `import pymupdf4llm` succeed but `to_markdown` (Layout mode) raises `ModuleNotFoundError` from inside the layout model loader. Blocking `networkx` had no effect on a text page. |
| OCR | Layout mode can OCR pages (`use_ocr=True` default) when an OCR engine (RapidOCR, Tesseract, Paddle — names from module listing and docs) is installed and the page "meets the default criteria" (e.g. image-only pages). With none installed, no OCR happens and only the warning above is printed. leafmark scope: OCR out of scope. |

**Recommendation for leafmark.** The classic engine is the reproducible reference: deterministic,
documented parameters, no model. Target it for byte-level fidelity; offer a Layout-style
*renderer* (one paragraph per box, see 02 §B) only as an optional output style.

## 3. `to_markdown` — parameters

Wrapper signature is `(*args, **kwargs)`; the real signatures were read with `inspect.signature`
on the classic function and from the conversion docs for Layout mode.

Classic signature (verbatim from `inspect.signature`):

```
to_markdown(doc, *, pages=None, hdr_info=None, write_images=False, embed_images=False,
            ignore_images=False, ignore_graphics=False, detect_bg_color=True, image_path='',
            image_format='png', image_size_limit=0.05, filename=None, force_text=True,
            page_chunks=False, page_separators=False, margins=0, dpi=150, page_width=612,
            page_height=None, table_strategy='lines_strict', table_output='markdown',
            graphics_limit=None, fontsize_limit=3, ignore_code=False, extract_words=False,
            show_progress=False, use_glyphs=False, ignore_alpha=False, **kwargs) -> str
```

Unknown keywords are **silently ignored** in both modes (`bogus_kw=1` → no error).

| Parameter | Type / default | Mode | Documented effect | Observed (classic unless noted) |
|---|---|---|---|---|
| `doc` | `Document` or `str` path | both | input | A path is opened internally; `pathlib.Path`/bytes need a `Document`. Encrypted-unauthenticated doc → `ValueError('document closed or encrypted')`. |
| `pages` | list/range/int/None, `None` | both | 0-based pages; sorted, de-duplicated | Classic: **order and duplicates are kept as given** (`pages=[3,1,1]` emitted page 3, page 1, page 1); negative indices accepted (`[-1]` = last page); out-of-range → `IndexError('page 5 not in document')`. Layout: out of range → `ValueError("'pages' parameter must be None, int, or a sequence of ints < 1.")` (the number is the page count). |
| `hdr_info` | callable / object with `get_header_id` / `False` / `None` | classic | header detection override | `None` → document-wide font-size scan (`IdentifyHeaders`). `False` → no `#` headers at all. A callable gets `(span, page=None)` and returns `""` or `"#"*n + " "`. |
| `write_images` | bool, False | both | save image/graphics regions as files and reference them | Classic: regions are **rendered** at `dpi` (not the raw embedded image) and written as `{image_path}/{basename}-{pno}-{i}.{image_format}` where `basename` is the file name *including* `.pdf`, `pno` 0-based, `i` 0-based per page; Markdown `![](path)`. Layout: `{basename}-{pno:04d}-{box:02d}.png` with 1-based page and the layout box index. |
| `embed_images` | bool, False | both | inline base64 | `![](data:image/png;base64,....)`; mutually exclusive with `write_images`; `image_path` ignored. |
| `ignore_images` | bool, False | classic | disregard images | |
| `ignore_graphics` | bool, False | classic | disregard vector graphics (also disables table detection) | |
| `detect_bg_color` | bool, True | classic | ignore text/vectors in the page background colour | On a plain white page white text was **still output** (no background fill → nothing detected). |
| `image_path` | str, `''` | both | folder for written images | `''` = current directory; folder created if missing. |
| `image_format` | str, `'png'` | both | extension/format | |
| `image_size_limit` | float in [0,1), 0.05 | classic | images with width or height ≤ this fraction of the page dimension are ignored | A 20×20 pt image on a 595 pt page was ignored. |
| `filename` | str/None | both | base name for written images | for in-memory docs |
| `force_text` | bool, True | both | output text that overlaps images/graphics after the image reference | Classic: text drawn **over** an image was dropped in all settings tried (see 02 rule C11). |
| `page_chunks` | bool, False | both | return `list[dict]` per page | see §5 |
| `page_separators` | bool, False | both | separator after each page | Classic: `"\n\n--- end of page=N ---\n\n"` with 0-based N. Layout: `"--- end of page.page_number=N ---"` with 1-based N (the literal text `page.page_number`). |
| `margins` | float or 2/4-sequence, 0 | classic | ignore content in border areas: one value = all sides; 2 = (top,bottom); 4 = (left,top,right,bottom) | `margins=50` removed a header at y≈30 and footer at y≈820. |
| `dpi` | int, 150 | both | resolution of written/embedded images | A 200 pt-wide region produced a 417 px PNG (200·150/72). |
| `page_width` / `page_height` | 612 / None | both | layout size for reflowable inputs only | ignored for PDF |
| `table_strategy` | str, `'lines_strict'` | classic | table detection: `'lines_strict'` ignores fill-only backgrounds; `'lines'` uses all vectors; `None` disables tables | `None` → table text appears as ordinary lines (02 C9). |
| `table_output` | `'markdown'` / `'html'` | both | table rendering | `'html'` → single-line `<table><tr><th>…</th></tr><tr><td>…</td></tr></table>` with `colspan` for merged cells. |
| `graphics_limit` | int/None | classic | if a page has more vector paths than this, ignore all vectors | |
| `fontsize_limit` | float, 3 | classic | ignore text smaller than this | **No observable effect** in experiments: 1 pt and 2 pt text was still emitted with the default and with `fontsize_limit=9`. Treat as no-op (or as affecting only the header scan). |
| `ignore_code` | bool, False | both | no code blocks for monospaced text | Classic: monospaced lines are no longer fenced; each monospaced line becomes inline `` `…` `` (02 C6). |
| `extract_words` | bool, False | classic | forces `page_chunks=True`, adds `words`, sets `ignore_code=True` | `words` tuples like `get_text("words")` in output order. |
| `show_progress` | bool, False | both | progress bar (tqdm if installed) | |
| `use_glyphs` | bool, False | classic | glyph numbers for unmappable characters | default: unmappable characters become U+FFFD `�`. |
| `ignore_alpha` | bool, False | classic | include fully transparent text when True | default excludes alpha=0 text. Text with render mode 3 (invisible) is always dropped in classic. |
| `header` / `footer` | bool, True | Layout | drop `page-header`/`page-footer` boxes when False | Classic ignores them (header still printed). |
| `use_ocr`, `force_ocr`, `ocr_dpi`(150), `ocr_language`('eng'), `ocr_function` | | Layout | OCR control | out of leafmark scope |
| `invisible_text` | `None`/`"KEEP"`/`"IGNORE"`/`"KEEP_UNLESS_VISIBLE_TEXT_EXISTS"` | Layout | invisible-text policy (2.3) | non-default value without Layout → `ValueError` (docs) |
| `use_chart` | bool, False | Layout | charts → tables (needs `pymupdf-chart`) | out of scope |

## 4. Other public functions

| Name | Signature | Behaviour |
|---|---|---|
| `to_text(doc, **kw)` | wrapper | Layout only. Same box pipeline, plain text: each box's lines joined by spaces, box ends `" \n\n"`; pictures appear as a line `==> picture [w x h] <==` per docs. |
| `to_json(doc, **kw)` | wrapper | Layout only. JSON string: `{"filename","page_count","toc","pages":[{"page_number"(1-based),"width","height","boxes":[{"x0","y0","x1","y1","boxclass","image","table","max_fontsize","header_level","textlines":[{"bbox","spans":[<get_text dict span>]}]}]}]}` (observed). |
| `to_chunks(doc, **kw)` | wrapper → `ChunkedDocument` | Layout only. Token-budgeted RAG chunks (`max_tokens`=400, `min_tokens`=120, `breakpoint_threshold`=0.5, `merge_small_chunks`=True, `table_mode`='preserve', `table_output`='markdown', `respect_section_starts`=True, `header_footer_mode`='exclude', `sentence_splitter`='default', `tokenizer`=None, `weights`=None; unknown kw → `TypeError`). Out of leafmark v1 scope. |
| `use_layout(yes)` | `(yes)` | global engine switch, §2 |
| `get_key_values(doc, xrefs=False, **kwargs)` | | AcroForm fields → `{qualified_name: {"field_value": str, "pages": [0-based...], "terminal": bool, ["xref": int]}}`; pushbuttons excluded; `{}` without widgets; extra kwargs ignored with a warning. Works in both modes. |
| `convert_batch(inputs, *, workers=None, streaming=False, out_dir=None, backend='md', options=None, consumer=None, consumer_kwargs=None, progress_callback=None, persistent=False)` | | batch conversion "using the selected strategy" (multi-process). |
| `LlamaMarkdownReader(*args, **kwargs)` | | builds a LlamaIndex `PDFMarkdownReader(meta_filter=None)`; `load_data(file_path, extra_info=None)` returns one LlamaIndex document per page (from `page_chunks`). Without `llama_index` installed: import error `Please install 'llama_index'.` (observed on the module import). |
| `IdentifyHeaders(doc, pages=None, body_limit=12, max_levels=6)` | class, classic | header table from font sizes; method `get_header_id(span, page=None) -> str`; attribute `header_id: dict[int,str]` (e.g. `{14: '# ', 12: '## '}`). Algorithm in 02 §A1. |
| `TocHeaders(doc)` | class, classic | header levels from `get_toc()`: a span whose text matches a TOC title on that page gets `"#"*level + " "`; no bookmarks → no headers. |

## 5. Return values

| Call | Returns |
|---|---|
| `to_markdown(..., page_chunks=False)` | `str`: concatenation of all selected pages (02 for formatting). |
| `to_markdown(..., page_chunks=True)` | `list[dict]`, one per selected page, in the order processed. |

### 5.1 Classic `page_chunks` dict (exact key order observed)

`['metadata', 'toc_items', 'tables', 'images', 'graphics', 'text', 'words']`

| Key | Type | Content |
|---|---|---|
| `metadata` | dict | `Document.metadata` (03 §3) **plus** `file_path` (the path string as given, or the document name), `page_count` (int), `page` (int, **1-based**). Note: the docs say `page_number`; classic 2.3 emits `page`. |
| `toc_items` | list | `[lvl, title, page]` entries of `get_toc()` whose (1-based) page equals this page. |
| `tables` | list[dict] | one per detected table: `{"bbox": (x0,y0,x1,y1), "rows": int, "columns": int}` per docs keys `bbox/row_count/col_count` (empty list when none). |
| `images` | list[dict] | `Page.get_image_info()` entries: `number, bbox (Rect), transform (6-tuple), width, height, colorspace (int n), cs-name ('DeviceRGB'…), xres, yres, bpc, size, has-mask`. |
| `graphics` | list | rectangles of clustered vector graphics (`Page.cluster_drawings`) that were treated as pictures. |
| `text` | str | the page's Markdown. Empty page → `''`. |
| `words` | list | `[]` unless `extract_words=True`; then `(x0,y0,x1,y1,word,block_no,line_no,word_no)` tuples in Markdown order. |

### 5.2 Layout `page_chunks` dict

`['metadata', 'toc_items', 'page_boxes', 'text']`; `metadata` has `page_number` (1-based) instead of
`page`. `page_boxes` = list of `{"index": int (reading order), "class": str, "bbox": (int,int,int,int)
(rounded, top-left origin, unrotated page), "pos": (start, stop)}` where `text[start:stop]` is the
box's Markdown.

## 6. `pymupdf4llm.helpers.pymupdf_rag` CLI (documented in its module docstring)

`python pymupdf_rag.py input.pdf [-pages PAGES]` writes `input.md`; PAGES is comma-separated items,
each a 1-based number or range `m-n`, `N` meaning the last page (e.g. `2-15,40,43-N`).
leafmark may offer the same page-spec syntax in its CLI.
