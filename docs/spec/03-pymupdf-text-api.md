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

## 6. `Page.get_text(option="text", *, clip=None, flags=None, textpage=None, sort=False, delimiters=None)`

Options: `"text"` (default), `"blocks"`, `"words"`, `"dict"`, `"rawdict"`, `"json"`, `"rawjson"`,
`"html"`, `"xhtml"`, `"xml"`. An unknown option raises (2.3: `AssertionError` with empty message).

### 6.1 Flag constants (`pymupdf.TEXT_*`)

| Constant | Value | MuPDF.js option name |
|---|---|---|
| `TEXT_PRESERVE_LIGATURES` | 1 | preserve-ligatures |
| `TEXT_PRESERVE_WHITESPACE` | 2 | preserve-whitespace |
| `TEXT_PRESERVE_IMAGES` | 4 | preserve-images |
| `TEXT_INHIBIT_SPACES` | 8 | inhibit-spaces |
| `TEXT_DEHYPHENATE` | 16 | dehyphenate |
| `TEXT_PRESERVE_SPANS` | 32 | preserve-spans |
| `TEXT_CLIP` (= `TEXT_MEDIABOX_CLIP`) | 64 | clip |
| `TEXT_CID_FOR_UNKNOWN_UNICODE` (= `TEXT_USE_CID_FOR_UNKNOWN_UNICODE`) | 128 | use-cid-for-unknown-unicode |
| `TEXT_COLLECT_STRUCTURE` | 256 | structured |
| `TEXT_ACCURATE_BBOXES` | 512 | accurate-bboxes |
| `TEXT_COLLECT_VECTORS` | 1024 | vectors |
| `TEXT_IGNORE_ACTUALTEXT` | 2048 | ignore-actualtext |
| `TEXT_SEGMENT` (= `TEXT_STEXT_SEGMENT`) | 4096 | segment |
| `TEXT_PARAGRAPH_BREAK` | 8192 | paragraph-break |
| `TEXT_TABLE_HUNT` | 16384 | table-hunt |
| `TEXT_COLLECT_STYLES` | 32768 | collect-styles |
| `TEXT_USE_GID_FOR_UNKNOWN_UNICODE` | 65536 | use-gid-for-unknown-unicode |
| `TEXT_CLIP_RECT` | 131072 | clip-rect |
| `TEXT_ACCURATE_ASCENDERS` | 262144 | accurate-ascenders |
| `TEXT_ACCURATE_SIDE_BEARINGS` | 524288 | accurate-side-bearings |
| `TEXT_LAZY_VECTORS` | 1048576 | lazy-vectors |
| `TEXT_FUZZY_VECTORS` | 2097152 | fuzzy-vectors |

Other `TEXT_*` constants are not extraction flags: `TEXT_ALIGN_LEFT/CENTER/RIGHT/JUSTIFY` 0/1/2/3,
`TEXT_ENCODING_LATIN/GREEK/CYRILLIC` 0/1/2, `TEXT_OUTPUT_TEXT/HTML/JSON/XML/XHTML` 0/1/2/3/4, and the
font-flag bits `TEXT_FONT_SUPERSCRIPT 1, TEXT_FONT_ITALIC 2, TEXT_FONT_SERIFED 4,
TEXT_FONT_MONOSPACED 8, TEXT_FONT_BOLD 16`.

Default flags per option (`flags=None`), from `pymupdf.TEXTFLAGS_*`:

| Option | Constant | Value | = |
|---|---|---|---|
| text, words, blocks, xml | `TEXTFLAGS_TEXT/WORDS/BLOCKS/XML` | 195 | LIGATURES + WHITESPACE + CLIP + CID_FOR_UNKNOWN |
| dict, rawdict, json, rawjson, html, xhtml | `TEXTFLAGS_DICT/RAWDICT/HTML/XHTML` | 199 | the above + PRESERVE_IMAGES |
| search | `TEXTFLAGS_SEARCH` | 210 | WHITESPACE + DEHYPHENATE + CLIP + CID_FOR_UNKNOWN |

Passing `flags` replaces the default entirely.

Observable flag effects:

| Flag | Effect seen |
|---|---|
| PRESERVE_LIGATURES on (default) | `ﬁ ﬂ ﬃ` (U+FB01…) kept as single code points; off → expanded to `fi fl ffi`; Arabic presentation forms (U+FE70…) decomposed to base letters when off. |
| PRESERVE_WHITESPACE off | tab (code 9 shown as `\t`) becomes a space; other text unchanged. |
| INHIBIT_SPACES | no synthetic spaces for gaps: `[(Hello) -500 (World)] TJ` → `HelloWorld` instead of `Hello World`. |
| DEHYPHENATE | a line ending in `-` is merged with the next line without the hyphen: `2014 English-⏎to-German` → `2014 Englishto-German`. |
| CID_FOR_UNKNOWN_UNICODE on (default) | unmappable glyph → its CID/glyph index as the code point (Identity-H font without ToUnicode: `Identity H text` → `,GHQWLW\\\x03+\x03WH[W`), char_flags bit 128 set; off → U+FFFD. |
| CLIP on (default) | glyphs outside the clip path are dropped (`Clipped away partially` → `away partially`); off → kept. Text outside the CropBox is absent in both cases. |
| COLLECT_STYLES | spans get strike-out (char_flags +1), underline (+2) from nearby horizontal lines; duplicated overprinted text ("fake bold") is **merged into one span** with char_flags bold bit (8): `Fake bold`×2 → one span, char_flags 24. Without it both copies are returned. |
| PRESERVE_IMAGES | image blocks (type 1) appear in dict/blocks output. |

### 6.2 `"text"`

Plain string. Every line ends with `"\n"`; **no blank line between blocks** (`'line 0…\nline 1…\n…'`
for separate blocks). Blocks appear in content-stream order (not sorted): a footer drawn second in
the stream appears second. Spans of a line are concatenated without separators (spaces come from
the PDF or from synthetic gap spaces, §7). Empty page → `''`.

`sort=True` (2.3: "better matches visual page layout"): lines are ordered top-to-bottom, and lines
sharing a baseline across columns are put on **one output line padded with spaces** to approximate
their horizontal positions; vertical gaps become blank lines:
`'Running Header Text\nCol1 line 1 words words                          Col2 line 1 words words\n…'`,
`'Table below:\n\nName                             Qty                              Price\n…'`.
The padding width is not a fixed character grid (≈3.6–5 pt per space in probes) — approximate.

### 6.3 `"blocks"`

`list[tuple]` of `(x0, y0, x1, y1, text, block_no, block_type)`; `block_type` 0 text, 1 image.
Text = the block's lines each terminated by `"\n"`. Image blocks only appear when
PRESERVE_IMAGES is in `flags` (not in the default 195); their text is
`'<image: DeviceRGB, width: 64, height: 64, bpc: 8>\n'`. `block_no` is the block number in the
(unsorted) block list; image blocks consume numbers too. `sort=True` sorts by (y1, x0) of the block
(header first, then columns left to right in the probe).

### 6.4 `"words"`

`list[tuple]` `(x0, y0, x1, y1, word, block_no, line_no, word_no)`. A word is a maximal run of
non-space characters (spaces including synthetic gap spaces split words; punctuation stays attached:
`'provided,'`, `'Vaswani∗'`). `word_no` restarts per line, `line_no` per block. The bbox is the union
of the word's character boxes, so a word spanning fonts gets their union height.
`delimiters=".,"` adds extra separator characters, which are removed (`'follows.'` → `'follows'`).

### 6.5 `"dict"` / `"json"` / `"rawdict"` / `"rawjson"`

Page: `{"width": float, "height": float, "blocks": [...]}` (width/height = unrotated CropBox size).

Text block (`type` 0), key order: `type, number, flags (int, 0 seen), bbox, lines`.
Line: `spans, wmode (0 horizontal, 1 vertical), dir (unit vector (cos, sin) in the y-down unrotated
frame: (1,0) normal, (0,-1) text running upwards, (-1,0) upside-down), bbox`.
Span key order: `size, flags, bidi, char_flags, font, color, alpha, ascender, descender, text,
origin, bbox`.

| Span key | Type | Meaning (observed) |
|---|---|---|
| `size` | float | effective font size = font size × √\|det\| of the text-space scaling (Tf 12 with `Tz 50` → 8.49; `Tm 2 0 0 2` with Tf 12 → 24.0) |
| `flags` | int | bit 1 superscript (span smaller and raised relative to the line), 2 italic, 4 serif, 8 monospaced, 16 bold (from font name/descriptor: Helvetica 0, Helvetica-Bold 16, Helvetica-Oblique 2, Times-Roman 4, Times-Bold 20, Times-Italic 6, Courier 8, Courier-Bold 24, Symbol 0) |
| `bidi` | int | bidi level, 0 for LTR |
| `char_flags` | int | 1 strike-out, 2 underline, 4 synthetic, 8 bold (fake-bold detected), 16 filled, 32 stroked, 64 clipped, 128 Unicode is a CID, 256 Unicode is a GID, 512 synthetic large. Normal fill text = 16; Tr 1 stroked = 32; Tr 2 = 48 (with COLLECT_STYLES); Tr 3 invisible = 0 |
| `font` | str | base font name with the subset prefix removed (`'Arial Regular'` for BaseFont `JPQRLJ+Arial Regular`); `'Type3 (3 0 R)'` for Type 3 fonts |
| `color` | int | sRGB `0xRRGGBB` (`(1, .5, 0)` → `0xff8000`) |
| `alpha` | int | 0–255; invisible (Tr 3) text has alpha 0 |
| `ascender`, `descender` | float | font metrics in em (table below) |
| `text` | str | span text (dict/json); rawdict replaces it by `chars` |
| `origin` | (x, y) | baseline origin of the first character |
| `bbox` | (x0,y0,x1,y1) | x from first char origin to last char advance end; **y0 = origin.y − ascender·size, y1 = origin.y − descender·size** (Helvetica 11 pt at baseline 60 → 48.175 … 63.289) |

`rawdict` char: `{"origin": (x, y), "bbox": (…), "c": str, "synthetic": bool}`; synthetic marks
inserted gap spaces.

Image block (`type` 1) keys: `type, number, bbox, width, height, ext ('png', 'jpeg', …),
colorspace (n components), xres, yres, bpc, transform (6-tuple image matrix), size (bytes),
image (bytes in dict / base64 in json), mask`.

Ascender/descender reported for the non-embedded standard 14 fonts (MuPDF substitutes):

| Font | asc | desc | | Font | asc | desc |
|---|---|---|---|---|---|---|
| Helvetica | 1.075 | -0.299 | | Times-Roman | 1.053 | -0.281 |
| Helvetica-Bold | 1.070 | -0.307 | | Times-Bold | 1.044 | -0.341 |
| Helvetica-Oblique | 1.070 | -0.284 | | Times-Italic | 0.951 | -0.270 |
| Helvetica-BoldOblique | 1.073 | -0.309 | | Times-BoldItalic | 0.972 | -0.324 |
| Courier | 0.932 | -0.317 | | Courier-Bold | 1.007 | -0.393 |
| Courier-Oblique | 0.920 | -0.317 | | Courier-BoldOblique | 0.997 | -0.393 |
| Symbol | 1.010 | -0.293 | | ZapfDingbats | 0.819 | -0.144 (bbox height observed 1.0 em) |

For embedded TrueType fonts the values match the font's `hhea` ascender/descender ÷ unitsPerEm
(Arial: 0.905 / −0.212). leafmark must decide its own metric source for non-embedded fonts; the
values above are what PyMuPDF reports and determine bbox heights in fidelity tests.

### 6.6 `"html"`, `"xhtml"`, `"xml"` (existence only)

`html`: positioned `<div id="page0" style="width:595.0pt;height:842.0pt"><p style="top:…;left:…;line-height:…"><span style="font-family:…">…`.
`xhtml`: semantic `<div id="page0"><p>…</p><p><img … src="data:image/png;base64,…">`.
`xml`: `<page id="page0" width="595" height="842"><block bbox="…" justify="unknown"><line bbox="…" wmode="0" …>` with per-char elements.

### 6.7 `clip=`

`get_text(clip=rect)` keeps a character when its **glyph ink box** (tight outline, not the font
bbox) intersects the rectangle: clip x1 = 124.1 excludes an `S` whose advance box starts at 124.0,
x1 = 126 includes it; a clip whose bottom cuts through the cap height keeps tall letters only
(`'Titl\nSi\n24\n'`). Removing characters can split a line into several lines.

## 7. Grouping behaviour (blocks, lines, spans)

| Behaviour | Threshold (measured) |
|---|---|
| Synthetic space between two glyph runs on a line | horizontal gap ≥ **0.15 em** of the font size (TJ −140/1000 → no space, −150 → space; separate text objects 1.4 pt vs 1.6 pt apart at 10 pt). Same for Helvetica, Times, Courier, 10 and 20 pt. |
| New line within a block (same baseline) | gap ≥ **0.8 em** (TJ −800/1000) |
| Large `Tc` | `3 Tc` at 12 pt (0.25 em > 0.15) → `C h a r s p a c e d` |
| Large `Tw` | `20 Tw` → separate spans/lines on one baseline `'Word ', 'spaced ', 'text'` (text mode: `Word \nspaced \ntext`) |
| New block | baseline-to-baseline distance > ≈ **1.5 × font size** (measured for Helvetica/Times/Courier at 11 and 22 pt: split at 1.505–1.52 × size) |
| New span | any change of font, size, colour, flags or a synthetic break |
| Text rise `Ts` | stays in the same line; raised smaller text gets flags bit 1 (superscript) |
| RTL | runs of RTL characters drawn left-to-right are reversed into logical order (02 A11) |
| Vertical writing | `wmode` 1 is documented; an Identity-V probe with a non-embedded Adobe-Japan1 CIDFont produced `wmode` 0 and no usable Unicode in this build (see 05 #17). |
| Duplicates | identical overprinted text is kept twice unless COLLECT_STYLES (then merged + bold) |

## 8. Other Page methods used by pymupdf4llm (observable behaviour)

| Method | Signature | Behaviour |
|---|---|---|
| `get_links()` | `()` | list of dicts with `kind` (`LINK_URI`=2, `LINK_GOTO`=1, …), `from` (Rect), `uri` or `page`/`to` |
| `get_image_info(hashes=False, xrefs=False)` | | list of dicts as in 01 §5.1 `images` |
| `get_drawings(extended=False)` | | vector paths with `rect`, `items`, `fill`, `color`, `width` … |
| `cluster_drawings(clip=None, drawings=None, x_tolerance=3, y_tolerance=3, final_filter=True)` | | joins neighbouring drawing rectangles into cluster rects (used for "graphics") |
| `find_tables(**kwargs)` | | MuPDF/PyMuPDF table finder; tables from ruling lines (`strategy="lines"`), `.extract()`, `.to_markdown()`, `.header.names`, `.row_count`, `.col_count`; header may be taken from text above the table (02 A6.4) |
| `search_for(text, *, clip=None, quads=False, flags=None, textpage=None)` | | dehyphenating search |
| `get_textpage(clip=None, flags=0, matrix=None)` | | reusable TextPage |
| `get_layout(**kwargs)` | | Layout-model analysis (out of scope) |

## 9. Threading

The PyMuPDF docs state that PyMuPDF does not support running on multiple threads (wrong results
or crashes); parallelism is by `multiprocessing`, each process opening the file itself (documents
cannot be pickled). See 06.
