# Compatibility with pymupdf4llm 2.3 and PyMuPDF 2.3

leafmark's Python package matches **pymupdf4llm 2.3** (`to_markdown`, classic engine) and the
text-extraction members of **PyMuPDF 2.3** (MuPDF 1.28.7). Every public member of pymupdf4llm has
a row below; PyMuPDF's members are listed for the text surface, and the rest of PyMuPDF is grouped
by area. Behaviour was specified black-box (`docs/spec/`), never from source.

Status: **same** (same name, parameters, defaults, return shape and errors), **differs** (how is
stated), **not provided** (raises `AttributeError`, or `NotImplementedError` where the name exists).

## pymupdf4llm

| Member | Status | Notes |
|---|---|---|
| `to_markdown(doc, ...)` | same | classic engine output. Signature, defaults and `page_chunks` key order are generated from one Rust table (`markdown::Options`). Extra keyword `threads` (`None` = all cores, `1` = one thread); output identical for every value |
| `to_markdown(..., write_images=True / embed_images=True)` | differs | raises `NotImplementedError` (needs page rendering, phase 2) |
| `to_markdown(..., show_progress=True)` | differs | accepted; no progress bar is drawn |
| `to_markdown(..., table_strategy='text')` | differs | raises `ValueError`; `'lines_strict'`, `'lines'` and `None` are supported |
| `to_markdown(doc=<pymupdf.Document>)` | same | any object with `tobytes()` is accepted, so code that opens with PyMuPDF keeps working |
| unknown keywords | same | ignored, as pymupdf4llm does |
| `page_chunks` `images` records | differs | no pixels: `ext` is `""`, `size` is 0, `number` is the image's index on the page |
| default engine (`use_layout(True)`, the 2.3 default) | not provided | a machine-learned model whose weights ship inside the AGPL wheel; `use_layout(True)` raises `NotImplementedError` naming the reason. `use_layout(False)` is accepted |
| `to_text`, `to_json`, `to_chunks` | same | raise pymupdf4llm's own classic-mode `NotImplementedError` message |
| `IdentifyHeaders(doc, pages=None, body_limit=12, max_levels=6)` | same | `get_header_id(span, page=None)`, `header_id` |
| `TocHeaders(doc)` | same | |
| `hdr_info=` callable / object / `False` / `None` | same | the span passed to a callable is a `get_text("dict")` span dict with a `Rect` bbox |
| `version`, `VERSION` | differs | leafmark's own version |
| `get_key_values` | not provided | AcroForm values are outside the text scope |
| `convert_batch` | not provided | use `threads=` on one call, or a process pool |
| `LlamaMarkdownReader` | not provided | wrap `to_markdown(page_chunks=True)` |

## PyMuPDF: documents

| Member | Status | Notes |
|---|---|---|
| `open(filename=None, stream=None, filetype=None)`, `open("pdf", data)`, `Document(...)` | differs | PDF only: EPUB, XPS, images and text files raise `FileDataError`. `open()` with no input (a new empty PDF) is not provided |
| exceptions `FileNotFoundError`, `FileDataError`, `EmptyFileError` | same | class names, bases (`RuntimeError`) and messages |
| `page_count`, `len()`, iteration, `doc[i]`, `load_page(i)` | same | except `doc[-n]` past the start raises `IndexError` (PyMuPDF returns page 0) |
| `metadata` | same | keys, order, raw date strings, `encryption` string, `None` while locked; reading it after `close()` raises |
| `get_toc(simple=True)` | same | |
| `get_toc(simple=False)` | differs | the details dict has no `collapse` key |
| `is_encrypted`, `needs_pass`, `authenticate(pw)` | same | 0 / 1 / 2 / 4 / 6 results |
| `permissions` | not provided | |
| `is_pdf`, `name`, `close`, `is_closed`, context manager, `tobytes()` | same | `tobytes()` returns the input bytes unchanged (no re-serialisation) |
| `get_text_pages(option, flags=, sort=, threads=)` | leafmark only | every page in parallel in one call |

## PyMuPDF: pages

| Member | Status | Notes |
|---|---|---|
| `number`, `rect`, `bound()`, `rotation`, `mediabox`, `cropbox`, `parent` | same | |
| `get_text("text")`, `("blocks")`, `("words")`, `("dict")`, `("json")`, `("rawdict")`, `("rawjson")` | same | key order, tuple layout, flags, coordinates; residual differences are measured in the README's fidelity table |
| `get_text(..., clip=, flags=, sort=, delimiters=)` | same | `sort=True` with `dict` raises `ValueError` |
| `get_text("html" / "xhtml" / "xml")` | not provided | raises `ValueError` |
| `get_text(textpage=...)`, `get_textpage()` | not provided | `textpage` must be `None` |
| span `ascender` / `descender` for non-embedded standard fonts | differs | from the Adobe AFM metrics; PyMuPDF reports its substitute fonts' values (spec 03b §6.5) |
| image `transform` | differs | sign convention of the image matrix |
| `find_tables`, `get_drawings`, `cluster_drawings`, `get_links`, `get_image_info`, `search_for` | not provided | used internally by `to_markdown`; not exposed in 0.1 |
| `get_pixmap`, `Pixmap` | not provided | rendering is phase 2 (docs/design/09-rendering.md) |

## PyMuPDF: `TOOLS`

| Member | Status | Notes |
|---|---|---|
| `TOOLS.mupdf_warnings(reset=1)`, `reset_mupdf_warnings()` | differs | leafmark keeps no MuPDF message store: always `""` (a clean document gives `""` in PyMuPDF too; a repaired or damaged one does not) |
| `TOOLS.mupdf_display_errors(on=None)`, `mupdf_display_warnings(on=None)` | same | defaults `1` / `0` as ints until first set, then bools; leafmark prints no MuPDF messages either way |
| `TOOLS.set_small_glyph_heights`, `set_subset_fontnames`, `unset_quad_corrections` | differs | query and `False` return `False`; `True` raises `NotImplementedError` (it would change text geometry) |
| `TOOLS.gen_id()` | same | 1, 2, 3, … per process |
| other `TOOLS` members (`mupdf_version`, store, anti-aliasing, ICC, …) | not provided | `AttributeError` |

## PyMuPDF: everything else

Editing and saving (`save`, `insert_page`, `delete_page`, `set_metadata`, `insert_text`, …),
annotations and widgets, redaction, embedded files, OCR, fonts and `Story`/layout output, and
non-PDF formats are **not provided**: leafmark is a reader for text and structure. Accessing them
raises `AttributeError`.

## `TEXT_*` constants

All extraction flags (`TEXT_PRESERVE_LIGATURES` … `TEXT_FUZZY_VECTORS`), the `TEXTFLAGS_*` defaults
(195, 199, 210) and the font-flag bits have PyMuPDF's names and values. Flags that change
PyMuPDF's internal analysis without a text-output effect leafmark reproduces
(`TEXT_COLLECT_STRUCTURE`, `TEXT_TABLE_HUNT`, `TEXT_SEGMENT`, `TEXT_COLLECT_VECTORS`,
`TEXT_LAZY_VECTORS`, `TEXT_FUZZY_VECTORS`, `TEXT_ACCURATE_*`) are accepted and have no effect.

## Rust and JavaScript

The Rust crate (`leafmark`) and the npm package (`@avarok/leafmark`) have their own APIs; see
[design/01-interface.md](design/01-interface.md). The npm package follows MuPDF.js naming for its
document subset (`Document.openDocument`, `countPages`, `loadPage`, `getMetaData`, `loadOutline`,
`toStructuredText().asText()/asJSON()`) and adds `toMarkdown`.
