# 02 — Observable Markdown rules of `to_markdown` (pymupdf4llm 2.3)

Part A specifies the **classic engine** (`pymupdf4llm.use_layout(False)`), which leafmark should
reproduce. Part B specifies the **Layout engine** (the 2.3 default) as a rendering style only.
Every rule cites the probe that showed it. Probe PDFs were generated with PyMuPDF's writing API
(`Page.insert_text`, `draw_line`, `insert_image`, `insert_link`; base-14 fonts `helv` Helvetica,
`hebo` Helvetica-Bold, `heit` Helvetica-Oblique, `hebi` Helvetica-BoldOblique, `cour` Courier,
`cobo`/`coit` Courier Bold/Oblique, `tiro`/`tibo` Times) or written as raw PDF bytes; generator
inputs are described inline. Body text is 11 pt Helvetica unless stated. `⏎` = `"\n"`.

Notation: "MuPDF block/line/span" means the structures of `Page.get_text("dict")` (03 §6.5).
The classic engine reads MuPDF's structured text with roughly these flags (inferred black-box,
03 §6): ligatures **not** preserved (expanded), **dehyphenation on**, collect-styles on
(strike-out/underline/fake-bold detection), clipping on, unknown glyphs → U+FFFD (not the CID).

---------------------------------------------------------------------------------------------

## Part A — classic engine

### A1. Heading detection (`hdr_info=None` → `IdentifyHeaders`)

| # | Rule | Evidence |
|---|---|---|
| A1.1 | The **whole document** is scanned once — also when `to_markdown(pages=…)` selects a subset (`hsizes.pdf` with `pages=[0]`: its 13/14 pt lines stay plain because page 1's 30…20 pt sizes fill the six levels); `IdentifyHeaders(doc, pages=…)` restricts the scan; each span's font size is **rounded to an integer** (Python-style `round`, so `12.5→12`, `13.5→14`) and weighted by its **character count** (whitespace-only text ignored). | Rounding: sizes {12.5, 13.5} → header map `{14:'# '}` (12.5 → 12, half-to-even); {12.49, 12.51} → `{13:'# '}`. `hfreq.pdf`: ten 14 pt "Hi" lines (20 chars) vs three 10 pt lines (231 chars) → body = 10, the 14 pt lines became `#`. |
| A1.2 | Body size = most frequent rounded size. Effective body limit = `max(body_limit, body size)` with `body_limit=12` default. Sizes `<=` the limit are body text, never headers. | `headings.pdf`: body 11, limit 12 → 13 pt becomes a header. `hsizes` page 0: 12.4/12.5 round to 12 → body. |
| A1.3 | Remaining sizes, **largest first**, get `#`, `##`, … up to `max_levels` (default 6, valid 1..6). Sizes beyond the `max_levels`-th distinct size are **body text** (not h6). | `hsizes.pdf` p1 sizes 30..14: 30→`#` … 20→`######`; 18, 16, 14 plain. `max_levels=2` on headings → `{24:'# ', 18:'## '}`. |
| A1.4 | `IdentifyHeaders.header_id` is that `{size:int → "#…# "}` map; `IdentifyHeaders.body_limit` attribute = smallest header size − 1. | headings: `{24:'# ',18:'## ',14:'### ',13:'#### '}`, body_limit 12; attention.pdf: `{20:'# ',17:'## '}`, 16. |
| A1.5 | A **line's** header level is decided by its **first span** only. | `small `(11)+`BIG`(20) → `small BIG` (no header); `BIG2 `(20)+`small2`(11) → `# BIG2 small2`. |
| A1.6 | Bold/italic do not make a header; a header keeps its inline styling inside the header line. | `**Bold Body Heading**` at body size stays a plain bold line; attention title → `## **Attention Is All You Need**`. |
| A1.7 | Consecutive lines of the same header level (same MuPDF block) are **joined with one space into one header line**. Different levels stay separate lines with a single `⏎` between them. | two 18 pt lines → `## Two line heading first part second part of heading`; `# Header A⏎## Header B smaller`. |
| A1.8 | No blank line is inserted **before** a header that follows body text in the same column region; a header line is followed by one blank line (`⏎⏎`), and by a second blank line when the next body block starts more than ~½ of its line height below the header **and** text preceded the header in the region (see A2.4). | `…frequency.⏎# Header A`; `# Title Size 24⏎⏎The quick…` (header first on page) vs `## Heading Size 18⏎⏎⏎The quick…`. |
| A1.9 | `hdr_info=False` → no headers; a callable `(span, page=None)->str` overrides per span (first span of line). | `lambda s,page=None: "### " if s["size"]>20 else ""` → `### Title Size 24`. |
| A1.10 | `TocHeaders(doc)` (needs a `Document`, a path string raises `AttributeError`) assigns levels from the outline instead of sizes. | |

### A2. Page assembly, line breaks and blank lines

| # | Rule | Evidence |
|---|---|---|
| A2.1 | **Lines are not reflowed.** Each output line corresponds to one visual text line; lines inside a paragraph are separated by a single `⏎`. | `headings`, `gaps`, corpus output. |
| A2.2 | Spans on the same baseline that MuPDF split into separate lines (horizontal gap ≥ 0.8 em, 03 §7) are re-joined into one output line with a single space. | `far` and `apart` 200 pt apart → `far apart`. |
| A2.3 | A new **MuPDF block** (vertical baseline distance > ~1.5 × font size starts one, 03 §7) inside the same column region adds **one blank line** before it. | `gaps.pdf`: line gaps 18–22 pt (11 pt font) → `line 3⏎⏎line 4`. |
| A2.4 | When the vertical gap between consecutive blocks' bounding boxes exceeds **half the line height** of the line (bbox height ≈ (ascender−descender)×size), output gets **two** blank lines (`⏎⏎⏎`). Threshold measured: Helvetica 11 pt 7.5–7.75 pt (half-height 7.56), Times 11 pt 7.25–7.5 (7.33), Helvetica 22 pt 15.0–15.25 (15.11), Times 22 pt 14.5–14.75 (14.67). Monospaced lines follow code-block rules instead (A5). | `gen5.py`/`gen6.py` scans. |
| A2.5 | Leading/trailing blank lines: the page text starts directly with content (no leading `⏎`). Each column region ends with `⏎⏎` after its last line (i.e. last line `⏎` + blank line), the page adds one more `⏎`; a typical page ends with `…last line⏎⏎⏎`. | all probes. |
| A2.6 | Pages are concatenated directly (no separator) unless `page_separators=True`, which appends `⏎⏎--- end of page=N ---⏎⏎` (N 0-based) after each page's text. An empty page contributes `''` (or only its separator). | `images.pdf` with an empty third page. |
| A2.7 | Line text is trimmed (leading/trailing spaces removed); every Unicode whitespace character (`str.isspace`, e.g. U+00A0, U+2009) becomes a space; then **one non-overlapping pass** replaces each two consecutive spaces by one (2→1, 3→2, 4→2, 5→3 spaces). Zero-width characters (U+200B, U+200D) are kept. | `ws.pdf`: `two  spaces→two spaces`, `three   spaces→three  spaces`, `five     →   `; `  leading spaces→leading spaces`. |
| A2.8 | **Dehyphenation**: a line ending in `-` (U+002D, including a WinAnsi soft hyphen 0xAD which MuPDF reports as `-`) is merged with the following line of the same block **without the hyphen and without a space**, regardless of case. The merged result is one output line. | `hyphen-⏎ated`→`hyphenated`; `lower-⏎Upper next`→`lowerUpper next`; corpus `English-⏎to-German`→`Englishto-German`. |
| A2.9 | Ligature code points are expanded: `ﬁ ﬂ ﬃ` → `fi fl ffi`; Arabic presentation forms are decomposed to base letters. | `lig.pdf` (Differences `/fi /fl /ffi`) → `find flow efficient`; Arabic `ﺍﺏﺡﺭﻡ` → `ابحرم`. |
| A2.10 | Characters with no Unicode mapping become U+FFFD `�` (not the glyph id). | Identity-H font without ToUnicode → all `�`; WinAnsi code 9 → `tab�here`. `use_glyphs=True` changes this (not probed). |
| A2.11 | No Unicode normalisation otherwise (`² ™ ½ ¼ —` kept). No Markdown escaping at all: `* _ \` # < > & | [ ] \` pass through literally. | `styles.pdf` "Specials" line; `ws.pdf`. |

### A3. Inline styling (span level)

Style comes from span `flags` (03 §6.5): bit 16 bold, bit 2 italic, bit 8 monospaced, bit 1
superscript; and from `char_flags` with collect-styles: strike-out (1), underline (2), bold (8,
fake bold). Colour and serif are ignored.

| # | Style | Markdown | Evidence |
|---|---|---|---|
| A3.1 | bold | `**text**` | `**bold words here**` |
| A3.2 | italic | `_text_` | `_italic words here_` |
| A3.3 | bold+italic | `**_text_**` (bold outside) | `**_bolditalic words here_**` |
| A3.4 | monospaced inside a non-mono line | `` `text` ``; with bold `` **`text`** ``; with italic `` _`text`_ `` | `plain **\`boldmono\`** plain _\`itmono\`_ end` |
| A3.5 | superscript (flag 1: span smaller and raised) | `<sup>text</sup>`; subscripts (lowered) get **no** markup | `E = mc <sup>2</sup>`; `H`+lowered`2`+`O` → `H2O` |
| A3.6 | strike-out (a horizontal line through the glyphs' middle) | `~~text~~`; with bold `**~~text~~**` | `~~struck text~~` |
| A3.7 | underline (horizontal line just below the baseline) | `<u>text</u>` | `<u>under text</u>`; bold header text sitting just above a table rule with tables disabled → `**<u>Name</u>**` (bold outside underline) |
| A3.8 | fake bold (identical text drawn twice, exactly or offset ~0.3 pt) | printed **once**, as `**text**` | `fakebold.pdf` → `**Fake bold**`, `**Exact dup**`; text render mode 2 (fill+stroke) is **not** bold |
| A3.9 | Spacing at style boundaries: when adjacent spans have different markup and there is no whitespace at the boundary, **one space is inserted**. Same-style adjacent spans are concatenated without a space. | `bold`+`italic`+`plain` (no spaces in PDF) → `**bold** _italic_ plain`; `x`+sup`2`+`+y` → `x <sup>2</sup> +y`; `Pre `+bold`linked`+` post` → `Pre **[linked](…)** post` |
| A3.10 | Styled text keeps its markers around the span text only (whitespace inside the span stays inside). | |
| A3.11 | Invisible text (render mode 3) and fully transparent text (alpha 0, unless `ignore_alpha=True`) are dropped. Text render mode 7 (clip only) is never extracted by MuPDF. | `render.pdf` → `Stroked one … Normal zero` |

### A4. Lists

| # | Rule | Evidence |
|---|---|---|
| A4.1 | A line whose first character is a **bullet character followed by a space** becomes `- ` + rest of line. Bullet set (observed, identical to `helpers.utils.startswith_bullet`): `* - > o ¶ ·` (U+002A U+002D U+003E U+006F U+00B6 U+00B7), U+2010–U+2015, `† ‡ •` (U+2020–U+2022), `−` U+2212, `∙` U+2219, the whole Geometric Shapes block U+25A0–U+25FF, private-use U+F0A7 and U+F0B7 (Symbol-font bullets), and U+FFFD. Not bullets: `+ ‣ ⁃ ✓ ➢ → ♦ ➔ ➤ ❖ ☐ ☑ ☒ ‧`. | `bullets2/3.pdf` |
| A4.2 | No space after the bullet → not a list item (`-dash`, `*star`, `•no space` kept verbatim). `of course…` is not a bullet; `o item` is. | `bullets3.pdf` |
| A4.3 | A bullet item is preceded by a blank line (`⏎⏎- item`), except at the very start of the page. Following non-bullet lines are not indented. | `lists.pdf`: `- First⏎⏎- Second⏎⏎- dash⏎⏎- star⏎1. numbered one⏎2. numbered two⏎a) letter item⏎⏎- square bullet` |
| A4.4 | Numbered/lettered items (`1.`, `2.`, `a)`, `1)`, `(a)`, `i.`, `10.`) are left verbatim, no blank line added, no renumbering. | same |
| A4.5 | A line consisting of a lone bullet glyph produced no output. | `bullets3.pdf` line `o` |
| A4.6 | No nesting levels are produced (indentation is ignored). | |

### A5. Code blocks (monospaced text)

| # | Rule | Evidence |
|---|---|---|
| A5.1 | Consecutive lines whose spans are all monospaced (flag 8) are wrapped in a fenced block: `` ```⏎line⏎line⏎```⏎ ``. Inline styles inside a fence are dropped. | `styles.pdf`; `all mono line `+bold mono → fenced `all mono line with bold`. |
| A5.2 | **Indentation inside code is lost** (each line is trimmed) — the content stream's leading spaces don't survive. Empty lines inside the region produce empty lines in the fence. | `    return x + 1` → `return x + 1` |
| A5.3 | Block separation inside code follows A2 (a new MuPDF block inside a code run inserts an empty line). | |
| A5.4 | Quirk: the fence is closed only when the next **non-header body** line arrives; header lines directly after a code run end up inside the fence. | `combo.pdf`: `` ```⏎indented code⏎deeper⏎back⏎⏎# **Heading Bold Big** _Heading Italic Big_⏎⏎``` `` |
| A5.5 | `ignore_code=True`: no fences; every monospaced line is wrapped inline as `` `line` ``. | `` `mono words here` ``, `` `def f(x):` `` |

### A6. Tables (MuPDF table finder, `table_strategy='lines_strict'`)

| # | Rule | Evidence |
|---|---|---|
| A6.1 | Tables are found from **ruling lines** (stroked/filled vector lines and rectangles); text aligned in columns without rules is **not** a table. | `tables.pdf` table 2 (no lines) → plain lines `Name Qty Price⏎⏎Apple 3 1.20⏎⏎…` (each row its own block). |
| A6.2 | Output is a GitHub pipe table without spaces: `|a|b|c|⏎|---|---|---|⏎|1|2|3|⏎`. One `|---|` per column regardless of content width/alignment. | `|Name|Qty|Price|⏎|---|---|---|⏎|Apple|3|1.20|` |
| A6.3 | The first row is the header row. Header cells are **not** bolded by classic even if bold in the PDF. | header row in Helvetica-Bold printed plain. |
| A6.4 | If the finder decides the header lies **outside** the table (text directly above the top rule), that text becomes the header row; missing header names become `Col1`, `Col2`, … (1-based column index). | `|Merged cell table:|Col2|Col3|`; attention Table 3 → `|Col1|train<br>N d …|`. |
| A6.5 | Merged (spanning) cells: the value is **repeated** in every spanned column. | `|Key|Span Header|Span Header|` |
| A6.6 | Empty cells → empty (`||`). Multi-line cell text is joined with `<br>`. | `|Long name here||9.99|`; corpus `train<br>steps`. |
| A6.7 | **No escaping** of `|` inside cells (the row gains an extra column). | `|Pear|x|10|0.50|` |
| A6.8 | Table text is not repeated as ordinary text; the table is placed at its reading-order position. Surrounding blank lines: the table is preceded by `⏎` (blank line) and followed by `⏎⏎⏎`; on corpus pages many extra empty lines (up to ~20) appeared before a table — treat the exact count as approximate. | `Table below:⏎⏎|Name|…|⏎…|⏎⏎⏎⏎Text after table.` |
| A6.9 | `table_output="html"`: `<table><tr><th>…</th>…</tr><tr><td>…</td>…</tr></table>` on one line; merged header cell gets `colspan="2"`; the row after a spanning header row is also rendered with `<th>`. | `tables.pdf` html |
| A6.10 | `page_chunks` `tables` entries: `{'bbox': (x0,y0,x1,y1), 'rows': int, 'columns': int}`. | `[{'bbox': (72.0, 80.0, 432.0, 160.0), 'rows': 4, 'columns': 3}, …]` |
| A6.11 | `table_strategy=None` or `ignore_graphics=True`: no tables; the cells' lines come out as text (underline detection may then mark text sitting on a rule as `<u>…</u>`). | `**<u>Name</u>** **<u>Qty</u>** …` |

### A7. Images and vector graphics

| # | Rule | Evidence |
|---|---|---|
| A7.1 | Default (`write_images=False`, `embed_images=False`): **no** placeholder is written for images or drawings; their area simply produces nothing. | `images.pdf` default output contains only text. |
| A7.2 | With `write_images`/`embed_images`: each image (larger than `image_size_limit`×page size in both dimensions) and each significant cluster of vector graphics becomes `![](path)` or `![](data:image/png;base64,…)`, rendered from the page region at `dpi`. Followed by `⏎⏎`. | `![](imgout/images.pdf-0-0.png)⏎⏎![](imgout/images.pdf-0-1.png)⏎` (second = 30 overlapping circles) |
| A7.3 | Placement: on the corpus figure page the reference appears at the figure's reading position (`![](…attention.pdf-2-0.png)⏎⏎Figure 1: …`). On synthetic pages whose images had no surrounding text region, references were appended **after all page text**, in top-to-bottom order. | `imgflow.pdf` vs `attention.pdf` p3 |
| A7.4 | Text lying **inside** an image area (e.g. a label over a picture) is omitted in the classic output (default and with `force_text` either way). | `imgflow.pdf` "Text over image" missing |
| A7.5 | Small images (≤ 5 % of page width or height) are ignored. | 20×20 pt image dropped |

### A8. Links

| # | Rule | Evidence |
|---|---|---|
| A8.1 | A span that overlaps a URI link rectangle is wrapped as `[span text](uri)` — the **whole span**, even if the link covers only some words. | `A link inside a longer sentence here.` (link over "longer") → whole line linked |
| A8.2 | Link markup sits **inside** style markers: `**[linked](https://ex.org/y)**`. | |
| A8.3 | `mailto:` and other URI schemes pass through unchanged; internal GoTo links (page destinations) produce **no** markup. | `[mail me](mailto:a@b.c)`; "Go to page two." plain |

### A9. What text is considered

| # | Rule | Evidence |
|---|---|---|
| A9.1 | Only **horizontal left-to-right text as it appears on the displayed (rotated) page** is output. On a page with `/Rotate 90/180/270` ordinary unrotated text is dropped completely; text whose own rotation cancels the page rotation is output. Vertical/rotated lines on unrotated pages are dropped. | `rotated.pdf`, `rot_matrix.pdf`, `inherit.pdf` (inherited /Rotate 90 → empty output) |
| A9.2 | Text outside the CropBox, and glyphs fully outside the current clipping path, are dropped (MuPDF clip flag). | `crop.pdf`: `Clipped away partially` → `away partially` |
| A9.3 | Annotation appearance streams (FreeText, form-field widgets) are part of the page text; pop-up/sticky-note contents and highlight annotations are not. | `annots.pdf` → `**FreeText annotation content**⏎⏎# **Widget value text**` (PyMuPDF-generated appearances) |
| A9.4 | Form XObject text is included in place. | `formx.pdf` |
| A9.5 | `/ActualText` replaces the marked glyphs. | `actualtext.pdf` → `REPLACED` |
| A9.6 | `margins` crops the considered page area (one value = all four sides). | `margins=50` drops header/footer |
| A9.7 | White-on-white text on a page without a background fill is output (`detect_bg_color` only reacts to a detected page background). | `hmisc.pdf` |

### A10. Reading order and columns

| # | Rule | Evidence |
|---|---|---|
| A10.1 | Text is grouped into column regions; regions are emitted top-to-bottom, and side-by-side regions left column first. A full-width header line comes first, a footer last. | `columns.pdf`: `Running Header Text⏎⏎⏎Col1 line 1…Col1 line 12⏎⏎⏎⏎Col2 line 1…⏎⏎⏎⏎Page 1` |
| A10.2 | Between column regions: the previous region ends with `⏎⏎` and the next region starts after one more blank line (observed `⏎⏎⏎⏎` between the two columns, `⏎⏎⏎` before a footer). | same |
| A10.3 | Within a region, lines are ordered by their vertical position, spans by x. | |

### A11. Right-to-left and other scripts

MuPDF reverses runs of RTL characters that are drawn left-to-right (visual order) into logical
order, and a neutral (space) adjacent to the run moves with it: Hebrew glyphs ש ל ו ם drawn
left-to-right followed by ` world` extract as ` םולשworld` (get_text), classic: `םולשworld`.
No bidi markup is added. CJK horizontal text extracts normally (`縦書き`).

### A12. Worked example (classic)

Input page (`headings.pdf`): 24 pt "Title Size 24", three 11 pt body lines, 18 pt heading,
three body lines, 14 pt, 13 pt headings, 8 pt and 2 pt notes. Output:

```
# Title Size 24⏎
⏎
The quick brown fox jumps over the lazy dog near the river bank today.⏎   (×3)
## Heading Size 18⏎
⏎
⏎
The quick … today.⏎ (×3)
### Sub Size 14⏎⏎⏎ … #### Minor Size 13⏎⏎⏎ …
today.⏎
⏎
⏎
Small note size 8⏎⏎⏎Tiny size 2 text⏎⏎⏎
```

---------------------------------------------------------------------------------------------

## Part B — Layout engine (default in 2.3), rendering conventions only

Box classification is model-based (not specifiable). Given boxes in reading order, rendering is:

| Box class | Markdown |
|---|---|
| `text`, `caption`, `page-header`, `page-footer`, `formula` | All lines of the box joined into **one paragraph with single spaces** (no line breaks), each box ends with `" ⏎⏎"` (note the trailing space). Inline styles as in A3 but without A3.9's extra spaces around superscripts (`x<sup>2</sup> +y`) and with original multiple spaces preserved. Dehyphenation as A2.8. |
| `title`, `section-header` | `#`×level + space + text + `" ⏎⏎"`; level comes from the box's font sizes; bold kept inside (`# **3.1 Encoder and Decoder Stacks** `). Size-only differences that the model calls `text` give no `#` (14 pt "Sub Size 14" stayed plain while 13 pt got `###`). |
| `list-item` | `- ` + text per item, each item `" ⏎⏎"`; numbered items keep their number (`1. numbered one`); a non-bullet item gets `- ` prepended (`- a) letter item`). |
| `footnote` | `> ` + text; a new `> ` line for each line that starts with a superscript. |
| `table` | Pipe table; header cells keep bold (`|**Name**|**Qty**|**Price**|`); merged cells leave the extra columns **empty** (`|Key|Span Header||`); `<br>` for in-cell breaks; styled cell text (`_N_`, `<sup>`). |
| `picture` | Nothing by default (blank lines only). With `write_images`: `![](<path>/<name>-<pppp>-<bb>.png)` surrounded by blank lines, where `pppp` is the 1-based page number padded to 4 digits and `bb` the box index padded to 2. Text drawn over a picture is output as a separate paragraph after it. |
| monospaced text | inline backticks, lines joined: `` `def f(x): return x + 1 print(f(2))` `` |

Page separators: `--- end of page.page_number=N ---` (1-based). Pages with rotated text behave as
A9.1. Header/footer boxes are dropped with `header=False`/`footer=False`.

---------------------------------------------------------------------------------------------

## Part C — open questions (black-box ambiguity)

| Question | Best characterisation | Experiment to refine |
|---|---|---|
| Exact column-region segmentation (A10) | Regions are unions of MuPDF blocks that are vertically close and horizontally overlapping; side-by-side regions split columns. | vary inter-column gap and vertical overlap in `columns.pdf`-style probes and diff |
| Blank-line count after headers / before tables | A1.8, A6.8 tables | differential harness against the reference on the corpus |
| `fontsize_limit` | no effect seen | probe with sizes 0.5–3 pt mixed into header-size statistics |
| Image placement (A7.3) | appended at page end when not inside a text column region | probe images between paragraphs of a *two-column* page |

A differential test harness (leafmark output vs reference output per corpus page, normalising
runs of blank lines) is the recommended way to calibrate the remaining whitespace details.
