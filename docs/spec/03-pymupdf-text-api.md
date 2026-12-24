# 03 — PyMuPDF 2.3 text-extraction surface (what `to_markdown` relies on)

PyMuPDF 2.3 = MuPDF 1.28.7 (`pymupdf.VersionBind == "2.3"`, `pymupdf.VersionFitz == "1.28.7"`,
`pymupdf.version == ('2.3', '1.28.7', None)`). `import fitz` is the same module object but emits
`FutureWarning: The \`fitz\` API is deprecated and will be removed in future. Use \`import pymupdf\` instead.`
Everything below is black-box observation plus public docs (pymupdf.readthedocs.io "app1",
"document", "recipes"); scripts are listed in SOURCES.md.

## 1. Opening documents

| Call | Result |
|---|---|
| `pymupdf.open()` | new empty PDF, `page_count == 0`, `metadata` has all keys with `''`, `format 'PDF 1.7'`, `encryption None`. Saving it raises `ValueError('cannot save with zero pages')`. |
| `pymupdf.open(path)` | type chosen by **file extension first**, then content. |
| `pymupdf.open(stream=bytes)` | type sniffed from content; `filetype="pdf"` forces PDF. |
| `pymupdf.open("pdf", bytes)` | positional form: first arg = filetype, second = data. |
| `with pymupdf.open(p) as doc:` | context manager; `doc.is_closed == True` afterwards. |
| `doc.close()` | afterwards `doc.page_count` → `ValueError('document closed')`. |

Errors (exception class names are PyMuPDF's own classes; `pymupdf.FileNotFoundError` is **not** a
subclass of the builtin `FileNotFoundError`; all derive from `RuntimeError`):

| Input | Exception | Message (exact) |
|---|---|---|
| missing path | `pymupdf.FileNotFoundError` (bases: `RuntimeError`) | `no such file: 'does_not_exist.pdf'` |
| a directory | `pymupdf.FileDataError` | `'.' is no file` |
| empty file | `pymupdf.EmptyFileError` (subclass of `FileDataError`) | `Cannot open empty file: filename='empty.bin'.` |
| empty bytes `stream=b""` | `EmptyFileError` | `Cannot open empty stream.` |
| non-PDF bytes | `FileDataError` | `Failed to open stream` |
| non-PDF content with `.pdf` extension, or `filetype="pdf"` | `FileDataError` | `Failed to open file 'notpdf.pdf' as type pdf.` |
| `.txt` file with text | opens as a 1-page text document (`is_pdf False`) | leafmark: refuse non-PDF input instead (scope). |
| PDF truncated to half its length | `FileDataError` | `Failed to open file 'trunc.pdf' as type pdf.` |
| broken `startxref` offset | opens, `doc.is_repaired == True`, content intact | |
| header + one object, no pages | opens, `is_repaired True`, `page_count 0` | |

## 2. Document properties

| Member | Behaviour |
|---|---|
| `page_count`, `len(doc)` | int, equal |
| iteration `for page in doc` | yields `Page` objects 0..n-1 |
| `doc[i]`, `doc.load_page(i)` | negative indices count from the end (`doc[-1].number == n-1`). `doc[n]` → `IndexError('page 756 not in document')`; `load_page(10**6)` → `ValueError('page not in document')`. |
| `is_pdf` | bool |
| `is_encrypted` | True while a password is still required; becomes False after successful `authenticate`. Documents encrypted with an **empty user password** report `False` from the start (e.g. ISO 32000 PDF, RC4-40). |
| `needs_pass` | int 0/1; stays `1` after successful authentication (it reports whether one was needed). |
| `authenticate(pw)` | returns **0** wrong password, **1** no password needed (unencrypted doc), **2** user password matched, **4** owner password matched (6 when both are equal per docs). On a doc with empty user password: `authenticate('')` → 2, `authenticate(owner)` → 4. |
| `permissions` | int bit field; `0` while locked; e.g. `-3900` when unlocked with print-only permission |
| `metadata` | dict, see §3; **`None`** while the document is still locked |
| `get_toc()` while locked | `ValueError('cannot initialize - document still encrypted')` |
| `load_page`/`get_text`/`to_markdown` while locked | `ValueError('document closed or encrypted')` |
| `page_count` while locked | still reported (1 in the probe) |

## 3. `Document.metadata`

Always exactly these keys, in this order:

`format, title, author, subject, keywords, creator, producer, creationDate, modDate, trapped, encryption`

| Key | Format | Examples (corpus) |
|---|---|---|
| `format` | `'PDF ' + header version` | `'PDF 1.5'`, `'PDF 1.7'` |
| `title`…`producer`, `trapped` | Info-dictionary text strings decoded (PDFDocEncoding or UTF-16BE with BOM) to `str`; missing → `''`; **no trimming** (`keywords` may end with `'\r\n'`, quotes kept) | `'Adam: A Method for Stochastic Optimization'`, `'pdfTeX-1.40.12'` |
| `creationDate`, `modDate` | the **raw PDF date string unchanged** (not parsed) | `'D:20170131010939Z'`, `"D:20080929101841-07'00'"`, `"D:20240102030405+05'30'"`, partial `'D:2023'` kept as is |
| `encryption` | `None` if not encrypted, else `'Standard V<v> R<r> <bits>-bit <alg>'` | `'Standard V1 R2 40-bit RC4'`, `'Standard V1 R3 40-bit RC4'`, `'Standard V2 R3 128-bit RC4'`, `'Standard V4 R4 128-bit AES'`, `'Standard V5 R6 256-bit AES'` |

Info keys other than the standard eight (e.g. `/Custom`) are not included. Escapes in literal
strings are decoded (`(T\351st \(x\))` → `'Tést (x)'`); UTF-16BE `<FEFF00C40042>` → `'ÄB'`.

## 4. `Document.get_toc(simple=True)`

`list[list]`, depth-first outline order: `[level:int (1-based), title:str, page:int (1-based, -1 if
none)]`. Example (ISO 32000): `[[1, 'Document management — Portable document format — Part 1: PDF 1.7', 1], [1, 'Contents Page', 3], [1, 'Foreword', 6], …]`.
`simple=False` appends a 4th item, a dict: `{'kind': 4 (LINK_NAMED for named dests; 1 LINK_GOTO), 'xref': int, 'page': 0-based, 'to': Point(x, y), 'zoom': float, 'nameddest': 'G1.778581'}` (plus colour/bold/italic/collapse keys in some cases per docs). No outline → `[]`.

## 5. `Page`

| Member | Behaviour |
|---|---|
| `number` | 0-based index |
| `rect` / `bound()` | CropBox size **after rotation**, origin (0,0): a 595×842 page with `/Rotate 90` has `rect == Rect(0, 0, 842, 595)` |
| `rotation` | 0/90/180/270 (inherited `/Rotate` honoured) |
| `mediabox` | MediaBox in PyMuPDF coordinates (y down), unrotated: `Rect(0.0, 0.0, 595.219970703125, 842.0)` |
| `cropbox` | CropBox in the same top-left-origin, unrotated coordinates: PDF CropBox `[100 100 500 700]` on a 612×792 MediaBox → `Rect(100.0, 92.0, 500.0, 692.0)`; `cropbox_position = Point(100, 92)` |
| `mediabox_size` | `Point(w, h)` |
| `rotation_matrix` | maps unrotated → rotated: 90 → `Matrix(0, 1, -1, 0, h, 0)` with h = unrotated height |

**Coordinate system of all text output**: points, origin at the **top-left of the CropBox**, y
increasing downwards, **unrotated** page (rotation ignored: a `/Rotate 90` page still reports
`width 595, height 842` in `get_text("dict")` and the same bboxes as the unrotated page).
A glyph at PDF user-space (150, 600) on CropBox `[100 100 500 700]` with 10 pt Helvetica has its
word bbox at `x0=50.0, y0=89.25` (=700−600−asc·size).

Sections 6–9 (`get_text`, grouping, other Page methods, threading) continue in `03b-get-text.md`.
