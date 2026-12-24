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
  previous character at its pen position. They have zero width and take the previous
  character's vertical extent.
- **Overprint**: a repeat of the same character within 0.1 em of the previous one is dropped.
- **Superscript** is a per-character span attribute. A character is a superscript when it is
  raised above the line's first baseline by more than 0.1 em of its own size. A raised run
  starts a new span even at the same size.
- Zero-size boxes do not grow span, line, block or word boxes (`Rect::include`).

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
