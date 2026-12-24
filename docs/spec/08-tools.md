# 08 — PyMuPDF's `TOOLS` object (process-wide switches and the message buffer)

Scope: the members of `pymupdf.TOOLS` as they matter to a text-extraction library. Sources: the
public "Tools" documentation page, the changelog, `inspect.signature`/`__doc__` of the installed
2.3 package, and black-box runs (`.spec-scratch/tools1.py` … `tools10.py`, see SOURCES.md).
Where the docs and the installed 2.3 disagree, **observed behaviour wins** and the docs claim is
recorded next to it.

## 1. What `TOOLS` is

- The docs describe a class `Tools` instantiated once as `TOOLS` at import time. In 2.3 there is no
  `pymupdf.Tools` name (`AttributeError`); `TOOLS` is itself a **class object** (`isinstance(TOOLS,
  type)`, `__name__ == 'TOOLS'`), and every public method is a `staticmethod`. Callers only ever
  write `pymupdf.TOOLS.<member>(...)`, so either shape satisfies them.
- All state behind it is **process-global**: settings and the message buffer are shared by every
  open document and survive `Document.close()`. Nothing is per-document or per-thread.
- Settings take effect for text pages created **after** the call; they are not stored in the file.

## 2. Member table

Relevance: **T** = affects or reports on text extraction, **t** = informational only, **–** =
rendering/annotation/editing, out of leafmark's scope (a stub that accepts the call is enough).

| Member | Signature (2.3) | Returns (observed) | Rel. | Notes |
|---|---|---|---|---|
| `mupdf_warnings` | `(reset=1)` | `str` | **T** | §3 |
| `reset_mupdf_warnings` | `()` | `None` | **T** | §3 |
| `mupdf_display_errors` | `(on=None)` | int/bool | **T** | §4 |
| `mupdf_display_warnings` | `(on=None)` | int/bool | **T** | §4 |
| `set_small_glyph_heights` | `(on=None)` | int/bool | **T** | §5.1 |
| `set_subset_fontnames` | `(on=None)` | int/bool | **T** | §5.2 |
| `unset_quad_corrections` | `(on=None)` | int/bool | **T** | §5.3 |
| `mupdf_version` | `()` | `str`, `'1.28.7'` | t | equals `pymupdf.VersionFitz` and `pymupdf.version[1]` |
| `fitz_config` | attribute | `dict[str, bool]` | t | §6 |
| `gen_id` | `()` | `int` | t | §6 |
| `store_size` | `()` | `None` in 2.3 | t | docs: int, bytes in the resource cache |
| `store_maxsize` | `()` | `None` in 2.3 | t | docs: int, default 268435456; 0 = unlimited |
| `store_shrink` | `(percent)` | `0` if percent ≥ 100, else `None` | t | frees that share of the cache, least recently used first |
| `glyph_cache_empty` | `()` | `None` | – | empties the glyph cache |
| `set_low_memory` | `(on=None)` | int/bool | – | docstring: toggles MuPDF device caching; not on the docs page |
| `set_aa_level` | `(level)` | `None` | – | anti-aliasing 0..8; see §6 for clamping |
| `show_aa_level` | `()` | `dict` | – | initially `{'graphics': 8, 'text': 8, 'graphics_min_line_width': 0.0}` |
| `set_graphics_min_line_width` | `(min_line_width)` | `None` | – | shows up in `show_aa_level()` |
| `set_icc` | `(on=0)` | `None` | – | ICC colour management on/off |
| `set_annot_stem` | `(stem=None)` | `str` | – | prefix for generated annot/widget/link ids, default `'fitz'`; `None` queries |
| `image_profile` | `(stream, keep_image=0)` | dict | – | image metadata; a too-short byte string raised `TypeError` |
| `set_font_width` | `(doc, xref, width)` | — | – | font editing |
| `JM_annot_id_stem` | attribute | `'fitz'` | – | current annot stem |
| `_le_*`, `_parse_da`, `_insert_contents`, … | private helpers | — | – | annotation drawing internals; do not reproduce |

## 3. The message buffer (`mupdf_warnings`, `reset_mupdf_warnings`)

The underlying engine reports problems through two channels, *errors* and *warnings*. PyMuPDF
copies **both** into one in-memory store; this store is independent of the display switches (§4).

- `mupdf_warnings(reset=1)` returns every stored message as **one `str`**, messages joined by
  `'\n'`, **no trailing newline**; an empty store gives `''` (not `None`, not a list).
  - `reset` is truthy-tested: with a true value (default) the store is emptied after reading; with
    `0`/`False` it is left intact and a second call returns the identical string.
  - Messages are stored **without** the `MuPDF error: ` / `MuPDF warning: ` prefixes used on
    display, so errors and warnings cannot be told apart in the buffer.
  - Order is chronological across all documents; nothing groups messages per document.
  - No bound observed: 3000 opens of a repaired file accumulated 9000 lines (≈285 kB) intact.
  - Identical consecutive messages were kept one per line (40 repeats of the same unknown-operator
    error → 40 lines). The changelog (1.23.7) says a trailing "… repeated N times …" note from
    the engine is included in the returned text when the engine produces one.
- `reset_mupdf_warnings()` empties the store and returns `None`.
- Failed opens still leave their messages behind (see table); a missing file adds nothing, because
  PyMuPDF rejects it before the engine sees it.

Observed buffer contents (fresh process, buffer reset before each case):

| Input | Buffer afterwards |
|---|---|
| `corpus/attention.pdf`, open + `get_text("dict")` on every page | `''` |
| valid 1-page PDF whose `startxref` offset points past the end (`is_repaired True`, text intact) | `format error: cannot recognize xref format` / `trying to repair broken xref` / `repairing PDF document` |
| `stream=b'%PDF-1.4\ngarbage'` (raises `FileDataError('Failed to open stream')`) | `syntax error: expected object number` / `format error: cannot find startxref` / `trying to repair broken xref` / `repairing PDF document` |
| missing path (`pymupdf.FileNotFoundError`) | `''` |
| content stream with FlateDecode filter over non-zlib bytes (text `''`) | `library error: zlib error: incorrect header check` / `read error; treating as end of file` |
| content with unknown operators `foo bar baz` after valid text (text kept) | one `syntax error: unknown keyword: 'foo'` line per operator, then `encountered syntax errors; page may not be correct` |
| `Do` on a missing XObject name | `syntax error: cannot find XObject resource 'Im9'` / `encountered syntax errors; page may not be correct` |
| unterminated string in content (text `''`) | `syntax error: syntax error in content stream` / `encountered syntax errors; page may not be correct` |
| `Tf` naming a font absent from Resources (text still extracted with a fallback, `font ''`) | `''` |

Content-stream messages appear when the page is **interpreted** (`get_text`), not at `open`;
xref/repair messages appear at `open`.

leafmark mapping: keep a global, append-only `Vec<String>` behind a mutex; every parser diagnostic
that the reference would emit (repair, filter failure, unknown operator, missing resource,
content-syntax error) pushes one line; `mupdf_warnings` joins with `'\n'`. Exact wording is a
compatibility nicety, not a requirement; the **presence/absence** pattern above is what callers
test (e.g. "buffer non-empty ⇒ file was damaged").

## 4. Display switches (`mupdf_display_errors`, `mupdf_display_warnings`)

- Signature `(on=None)`. `None` queries without changing; any other value is stored as
  `bool(on)`. Every call returns the setting **after** the call.
- Return type quirk: before the first set the query returns the int `1` (errors) / `0` (warnings);
  after any set it returns `True`/`False`. Treat as truthy.
- Defaults at import (observed): **errors displayed, warnings not displayed**. The docs page says
  both default to on; the changelog (1.18.11, 1.24.0 "do not log warnings to stdout") agrees with
  the observation.
- Display format: one line `MuPDF error: <message>` followed by an **empty line**, or one line
  `MuPDF warning: <message>` with no blank line after it. Written to **stdout** by default (not
  stderr); `pymupdf.set_messages(path=…|fd=…|stream=…|pylogging=…)` redirects it (observed: the
  same lines landed in the file).
- Switching either display off never affects the buffer (§3): all three configurations
  (default, both off, errors off) produced identical buffer contents.
- Messages the engine classes as warnings even though their text begins `format error:` /
  `syntax error:` (the xref-repair ones) are **not** shown while warnings display is off.

leafmark: `display_errors` default true, `display_warnings` default false, writing to stdout in
the format above; a library embedding should allow routing to `logging` instead.

## 5. Text-geometry switches (all `(on=None)`, same query/return rules as §4, default off)

### 5.1 `set_small_glyph_heights`
When on, char/span/line bboxes from `get_text` (`dict`, `rawdict`, `words`, `blocks`) and
`search_for` rectangles get a height of exactly the font size; when off, height follows the
font's ascender/descender (normally the line height). Docs: `html`/`xhtml`/`xml` are unaffected;
the switch is labelled experimental in the 1.18.5 changelog.
Observed, Helvetica 12 pt (`ascender 1.053`, `descender -0.281`): span bbox y `87.364–103.372`
(h 16.008) off → `90.528–102.528` (h 12.0) on; also overrides `TEXT_ACCURATE_BBOXES` (which
alone gives `91.804–100.12`). On attention.pdf (NimbusRomNo9L, 11.955 pt, `ascender 0.678`,
`descender -0.216`) the bbox height was already 11.955 and did not change.

### 5.2 `set_subset_fontnames`
When on, `font` in `dict`/`rawdict`/`json`/`rawjson` keeps the six-letter subset tag
(`'AECCXO+NimbusRomNo9L-Regu'`); off (default) strips it (`'NimbusRomNo9L-Regu'`). `html` output
was unaffected (no `+` in the font names). Directly relevant: pymupdf4llm's bold/italic/mono
detection reads span font names, so leafmark must strip tags by default.

### 5.3 `unset_quad_corrections`
When on, PyMuPDF stops reading the font's ascender/descender and assumes `0.8` / `-0.2` (docs:
a guard against rare crashes on fonts lacking them). Observed on attention p1: span `ascender`
`0.678 → 0.8`, `descender -0.216 → -0.2`, bbox y `72.896–84.852 → 73.857–84.545`, `origin`
unchanged; `words` and `search_for` rectangles move the same way. Changelog 2.2 records a
pymupdf4llm table-cell ligature bug that appeared only with this switch on.

## 6. Small informational members

- `gen_id()`: 1, 2, 3, … per process (first call in a fresh process returned 1); docs: not
  thread-safe, wraps back to 1 after `sys.maxsize`.
- `fitz_config` (2.3, macOS wheel), all `bool`: `base14 cbz epub html icc img jpx js pdf
  plotter-cmyk plotter-g plotter-n plotter-rgb svg tofu tofu-cjk tofu-cjk-ext tofu-cjk-lang
  tofu-emoji tofu-historic tofu-sil tofu-symbol xps` are `True`; `py-memory` is `False`. leafmark
  may expose an honest dict (e.g. `pdf True`, others `False`).
- Store: in 2.3 `store_size()`/`store_maxsize()` returned `None` even after extracting all of
  attention.pdf; `store_shrink(50)` → `None`, `store_shrink(100)` → `0`.
- `set_aa_level`: `4` → both 4; `99` → `{'graphics': 8, 'text': 0}`; `-3` → both 0 (the docs'
  "silently clamped" holds for graphics only). Irrelevant to text.

## 7. Requirements for leafmark (summary)

1. `TOOLS` exposes at least the **T** and **t** members with the signatures in §2; **–** members may
   exist as no-ops or raise `NotImplementedError` with a clear message (scope).
2. One process-global message store fed by both channels, read/reset exactly as in §3.
3. Display defaults and format exactly as in §4.
4. Geometry switches default off and change output as in §5; they are global and read when a page's
   text is extracted.
5. No member may change output silently between calls except through these switches.
