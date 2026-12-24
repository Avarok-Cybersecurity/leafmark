# 10 — Text extraction: decisions

Every rule below was measured black-box against PyMuPDF 2.3, using generated PDFs and the
corpus. None was taken from its source. Each one has a test under
`crates/leafmark/tests/`, and a negative control turned that test red. The thresholds are in
`src/stext/tune.rs`.

## Grouping

- **Space from a gap**: a space is inserted when the gap is at least 0.15 em of the new
  character's size. The comparison is a plain f32 `>=`, so it shares the reference's float
  noise at the exact boundary (llama2 p48/49, `TJ -800`). A gap over 0.30 em gives the space
  its own span with char flag 512. A synthetic space takes the style of the glyph that follows
  it. No space is inserted after a character outside `< U+0590` or `U+2000..U+20D0`. Spaces are
  suppressed only next to U+0020.
- **Lines and blocks**: two characters share a line when the perpendicular offset is under
  0.8 × the smaller size. A forward or backward jump of at least 0.8 × size starts a new line
  in the same block. A new line stays in the block when it starts no more than 0.5 pt to the
  right of the previous line's start, and its baseline is at most 1.5 × the smaller size away.
- **Combining marks** (U+0300–036F, 1AB0–1AFF, 1DC0–1DFF, 20D0–20FF, FE20–FE2F) attach to the
  previous character at its pen position. They have zero width and keep their own font's
  vertical extent, moved to the previous character's baseline; that extent grows the span,
  line, word and block boxes.
- **Overprint**: a repeat of the same character within 0.1 em of the previous one is dropped.
- **Superscript** is a per-character span attribute. A character is a superscript when it is
  raised above the line's first baseline by more than 0.1 em of its own size. A raised run
  starts a new span even at the same size.
- Point boxes (zero width and height) do not grow span, line, block or word boxes
  (`Rect::include`); a zero-width box with height does.
- **Empty boxes in the views**: `text` keeps every character. `dict` leaves out a line whose
  box is empty and a line's trailing spans whose box is empty; a block left with no lines
  reports `Rect::EMPTY` (`TextPage::dict_spans`, `dict_block_bbox`). `blocks` ends such a
  line without a newline. `words` leaves out empty words.
- **Positions**: the text matrix advances glyph by glyph in f32 (`Tm = translate(tx, 0) × Tm`),
  and each glyph's rendering matrix is `[size·Th 0 0 size 0 rise] × Tm × CTM`. This reproduces
  the reference's origins bit for bit, which the plain f32 `>=` above relies on.

## Fonts

- **Glyph names**: anything after `.` is dropped. Underscore names map by their first
  component unless the whole name is listed (`f_f`, `f_i`, `f_f_i`, ...). Accepted numeric
  forms: `uniXXXX` (exactly four hex digits, either case), `u` plus 1–6 hex digits, `a` plus
  two or more decimal digits, `G` plus two or more hex digits. Where the AGL lists a name
  twice, the first line wins. TeX names come from a supplement table derived black-box
  (`data/agl/supplement.txt`).
- **`u1F600`** decodes to U+1F600. The reference truncates it to U+F600. We keep the correct
  value on purpose: matching the truncation would emit a wrong character.
- **ToUnicode**: a target of U+FFFD, an empty target, or a single control character counts as
  unknown, and the encoding's value stands. A single TAB, LF or CR target becomes a space. A
  control character inside a longer target is kept.
- **Widths** are whole 1/1000 em: `/Widths`, `/W` and `/DW` round half up, `MissingWidth`
  and Type 3 widths (after FontMatrix) truncate. Codes outside `/Widths` take MissingWidth,
  even for a standard font. A standard font without `/Widths` measures the glyph by name,
  else its builtin encoding's glyph at that code, else its space.
- **Colour**: DeviceGray goes through the reference's colour management, which a measured
  table of per-channel 16-bit thresholds reproduces exactly (`interp/gray.rs`; 0.5 g is
  0x7F807F). DeviceCMYK is still the naive formula; the reference uses an ICC profile.
- **Metrics**: the descriptor's Ascent and Descent are used first, for every font. Without
  them, sfnts use their hhea, and embedded Type 1/CFF fonts report 0.8/−0.2 (FontBBox is not
  consulted). Standard-14 and substitute fonts use their own values otherwise. Character boxes
  are stretched so that ascender − descender is at least 1 em. Type 3 fonts use FontBBox ×
  FontMatrix, else the union of the `d1` boxes.
- **Style flags**:
  - Bold comes from "bold" in the name, ForceBold, or a Type 1 `/Weight`. The descriptor's
    FontWeight and ItalicAngle are ignored.
  - Italic comes from the name ("italic" or "oblique"), the Italic flag, or a Type 1
    ItalicAngle.
  - Serif is set for every Type 1/CFF program. A TrueType font is serif by its OS/2 family
    class (1–7), or when it has no OS/2 table. An unembedded font is serif unless it is
    substituted by a sans, mono or symbol standard font, or its descriptor clears the Serif
    bit.
  - Bold fonts also set char flag 8.

## Marked content

- The struct-tree ActualText is applied through `/StructParents` and the ParentTree,
  indexed by MCID. Only the element's own `/ActualText` counts, and never inside forms.
  `TEXT_IGNORE_ACTUALTEXT` turns it off.

## Encryption

- `authenticate` returns 2 × (is the user password) + 4 × (is the owner password) for every
  revision; one password that is both gives 6. For R5/R6 the candidate is checked against
  `/U` and `/O` directly (`doc/rev6.rs`), since the syntax layer accepts either silently.

## Speed

ms/page from `leafmark-dump --bench 5` (best run, open included) on an M-series Mac;
PyMuPDF is `get_text` in one Python process. Load average in brackets. "Before" is the
branch point (e63e90a), "after" is hayro-syntax 0.10 with this branch's changes.

| document | mode | before, 1 thread | after, 1 thread | after, all cores | PyMuPDF |
|---|---|---|---|---|---|
| iso32000 (756 pp) | text | 0.656 [5.5] | 0.283 [7.9] | 0.038 [7.9] | 2.748 [4.8] |
| iso32000 | words | 0.778 [5.5] | 0.396 [7.9] | 0.042 [7.9] | 4.502 [4.8] |
| iso32000 | dict | 0.744 [5.5] | 0.361 [7.9] | 0.041 [7.9] | 7.079 [4.8] |
| gpt3 (75 pp) | text | 0.177 [5.5] | 0.165 [7.9] | 0.027 [7.9] | 2.988 [4.8] |
| gpt3 | words | 0.313 [5.5] | 0.292 [7.9] | 0.035 [7.9] | 5.324 [4.8] |
| gpt3 | dict | 0.383 [5.5] | 0.367 [7.9] | 0.049 [7.9] | 32.245 [4.8] |
| attention (15 pp) | text | 0.922 [5.5] | 0.839 [7.5] | 0.340 [7.5] | 4.758 [4.8] |
| attention | words | 1.090 [5.5] | 0.956 [7.5] | 0.323 [7.5] | 6.666 [4.8] |
| attention | dict | 1.071 [5.5] | 0.992 [7.5] | 0.342 [7.5] | 14.638 [4.8] |

- Opening iso32000 went from 37–42 ms to about 5 ms, and extracting one page from 36 ms to
  4.3 ms: the ParentTree is now read lazily, node by node, through a per-document cache, and
  the classic xref table is skipped by subsection rather than scanned.
- All cores: iso32000 text over 16 threads went from 137 ms to 52 ms once glyphs stopped
  sharing one `Arc<Font>` refcount (4 threads 76 ms, 8 threads 66 ms), and to 29 ms with
  hayro-syntax 0.10. attention is bound by its few large pages.
- The opt-in `fast-inflate` feature (hayro-syntax `unsafe`: zlib-rs, memchr) takes iso32000
  text from 0.310 to 0.266 ms/page and attention from 0.924 to 0.787, with identical output.
  It is off by default because the core forbids `unsafe`.
- In `dict` and `words` serialisation, float formatting is 35–45 % of `leafmark-dump`'s time.
