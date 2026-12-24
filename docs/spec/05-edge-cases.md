# 05 — Edge cases (generated inputs → observed outputs)

All inputs were generated for this spec: raw PDF bytes written by a small own script (one page,
612×792 MediaBox, uncompressed content stream; `F1` = Helvetica, non-embedded, WinAnsiEncoding,
unless stated) or PyMuPDF's writing API. "get_text" = `page.get_text()` with default flags (195);
"spans" from `get_text("dict")`; "classic" = `to_markdown` after `use_layout(False)`; "layout" =
default `to_markdown`. `⏎` = newline. Files live in `.spec-scratch/edge/` (not committed); every
row gives enough to regenerate the input.

| # | Case | Input (content stream / construction) | get_text / spans | classic to_markdown | layout to_markdown |
|---|---|---|---|---|---|
| 1 | Ligatures via glyph names | Helvetica, Encoding `<< /BaseEncoding /WinAnsiEncoding /Differences [174 /fi /fl /ffi] >>`, `(\xaend \xafow e\xb0cient) Tj` | `ﬁnd ﬂow eﬃcient⏎` (U+FB01/2/3 kept) | `find flow efficient⏎⏎⏎` | `find flow efficient ⏎⏎` |
| 2 | Soft hyphen at line end | WinAnsi `(co\xad) Tj 0 -14 Td (operate soft) Tj` | `co-⏎operate soft⏎` (0xAD reported as U+002D) | `cooperate soft⏎…` | `co- ⏎⏎operate soft …` (here the model split the box) |
| 3 | Hard hyphen + next line | `(hard-)` / `(line next)`; `(lower-)` / `(Upper next)` | `hard-⏎line next⏎lower-⏎Upper next⏎` | `hardline next⏎lowerUpper next` — hyphen always removed, no case check | `hardline next lowerUpper next` |
| 4 | Type 3 font | `/Subtype /Type3`, FontMatrix 0.001, CharProcs `/a /b /g1` (filled rects), `/Differences [97 /a /b /g1]`, no ToUnicode, `(abc) Tj` at 24 | `abc⏎`; font `'Type3 (3 0 R)'`, size 24, bbox height = 1 em (68.0…92.0) | `abc` | `abc` |
| 5 | Non-AGL glyph names, no ToUnicode | Helvetica `/Differences [65 /g65 /uni0416 /u1F600]`, `(ABC) Tj` | `ÉЖ` — `uniXXXX` decoded (Ж); `u1F600` truncated to 16 bits (U+F600, a defect: leafmark should emit U+1F600 per AGL spec, 07 §5); `/g65` became `É` (not derivable from the name; looks like a glyph-index lookup in the substitute font) | same | same |
| 6 | No ToUnicode, embedded TrueType, Identity-H | Arial subset via PyMuPDF `insert_text(fontfile=…)`, then `/ToUnicode` removed | glyph indices as code points: `,GHQWLW\\\x03+\x03WH[W` for "Identity H text"; char_flags 144 (16+128) | every char `�` (U+FFFD); a few spans show spurious `**�**` | same `�` output, first line as `#` |
| 7 | Identity-H **with** ToUnicode | same font with PyMuPDF's ToUnicode | `Identity\xa0H\xa0text` (PyMuPDF's writer maps space to U+00A0) | `Identity H text` (NBSP→space) | `# Identity H text ` |
| 8 | Page rotation 90/180/270, text unrotated | `insert_text` then `set_rotation(r)` | text and coordinates identical to rotation 0 (unrotated frame); `page.rect` swaps w/h for 90/270 | rotated pages produce **no text at all** | same (only page 0 output) |
| 9 | Rotated page + counter-rotated text | `/Rotate R` page with text drawn rotated by R (`insert_text(rotate=R)`), R∈{90,180,270} | line `dir` (0,-1)/(−1,0)/(0,1) | text output (`page rot 90 text rot 90`); mismatched combinations dropped | same |
| 10 | Rotated text on unrotated page | `insert_text(rotate=90)` | `dir (0.0,-1.0)`, wmode 0 | dropped | dropped |
| 11 | `Tz` horizontal scaling | `50 Tz (Scaled fifty) Tj` | span size **8.49** (=12·√0.5) | `Scaled fifty` | `Scaled fifty …` |
| 12 | `Ts` rise | `5 Ts (Risen) Tj` on its own line | normal span, size 12 | `Risen` | |
| 13 | `Tc` char spacing | `3 Tc (Char spaced) Tj` at 12 pt | `C h a r s p a c e d` (gap 0.25 em > 0.15 em threshold) | `C h a r s p a c e d` | same |
| 14 | `Tw` word spacing | `20 Tw (Word spaced text) Tj` | three spans on one baseline; text mode `Word ⏎spaced ⏎text⏎` | `Word spaced text` (re-joined) | `Word spaced text` |
| 15 | Text matrix scale | `2 0 0 2 72 600 Tm (Matrix two) Tj`, Tf 12 | size 24 | `# Matrix two` (24 pt is a header size here) | `# Matrix two` |
| 16 | Render modes | `3 Tr (Invisible three)`, `1 Tr (Stroked one)`, `7 Tr (Clip seven)`, `0 Tr (Normal zero)` | `Invisible three⏎Stroked one⏎Normal zero⏎`; Tr3: alpha 0, char_flags 0; Tr1: char_flags 32; **Tr 7 never extracted** (even with flags=0) | `Stroked one⏎⏎⏎Normal zero` (invisible dropped) | `# Stroked one` `# Normal zero` |
| 17 | Vertical writing | Type0 `/Encoding /Identity-V`, CIDFontType0 `/KozMinPr6N-Regular`, CIDSystemInfo Adobe-Japan1-6, not embedded, `<034A034C034E>` | this build: `\x03J\x03L\x03N` (bytes not decoded as 2-byte CIDs), wmode 0 — no CJK fallback; **not a usable reference** | n/a | n/a |
| 18 | Text outside CropBox | CropBox `[0 300 612 792]`, text at y=100 and x=700 | absent (also with flags=0) | absent | absent |
| 19 | Partially clipped text | `q 300 650 100 20 re W n BT … 250 655 Td (Clipped away partially) Tj ET Q` | `away partially` (glyphs outside the clip removed; with flags=0 the whole string) | `away partially` | `away partially` |
| 20 | Fake bold (offset duplicate) | same string drawn twice, second at x+0.3 | two spans `Fake bold` (no dedup) | `**Fake bold**` once | `# **Fake bold**` |
| 21 | Exact overprint duplicate | same string twice at the same position | two identical spans; with COLLECT_STYLES merged into one, char_flags 24 | `**Exact dup**` | `# **Exact dup**` |
| 22 | Tr 2 (fill+stroke "bold") | `2 Tr 0.5 w (Tr2 bold) Tj` | char_flags 16 by default (48 with COLLECT_STYLES) | `Tr2 bold` (not bold) | `# Tr2 bold` |
| 23 | Right-to-left (Hebrew) | Arial, `insert_text("שלום world")` (glyphs placed left-to-right in logical order) | `\xa0םולשworld` — Hebrew run reversed, neighbouring space moved in front | `םולשworld` | `םולשworld` |
| 24 | Arabic (unshaped, isolated forms in font) | `insert_text("مرحبا")` | `ﺍﺏﺡﺭﻡ` presentation forms, reversed | `ابحرم` (decomposed to base letters, reversed) | same |
| 25 | Zero-width characters | `zero​width‍join﻿bom` | U+200B and U+200D kept; U+FEFF came back as `\x00` with char_flags 144 (no Unicode) | `zero​width‍join�bom` | same |
| 26 | Unicode spaces | `nbsp here and thin` | kept as U+00A0/U+2009 | `nbsp here and thin` | same |
| 27 | Multiple spaces in one string | `(two  spaces)`, 3, 4, 5 spaces | kept | 2→1, 3→2, 4→2, 5→3 (one-pass pair replacement) | kept verbatim |
| 28 | Leading/trailing spaces | `(  leading spaces)`, `(trailing spaces   )` | kept | trimmed | trimmed |
| 29 | Undefined WinAnsi code | `(tab\there)` | `tab\there` (code 9 passed through by CID fallback) | `tab�here` | `tab�here` |
| 30 | WinAnsi specials | `(\x80 \x93q\x94 \x96 \x85 \xe9 \xdf)` | `€ “q” – … é ß` | same | same |
| 31 | Symbol built-in encoding | `/BaseFont /Symbol`, `(abgpS)` | `αβγπΣ` | same | same |
| 32 | ZapfDingbats built-in | `(4nl)` | `\x14IG` — **no Unicode** (glyph indices); expected per AGL/zapfdingbats list: `✔●■`. leafmark should do better (07 §5). | `\x14IG` | same |
| 33 | MacRomanEncoding | Times-Roman, `(\x8e\xa5\xd2\xd3)` | `é•“”` | same | same |
| 34 | StandardEncoding (no /Encoding on Times) | `(\x27\x60\xa4)` | `’‘⁄` (quoteright, quoteleft, fraction) | same | same |
| 35 | Form XObject | `/Fx Do` with a Form containing `(In form) Tj`, `1 0 0 1 72 500 cm` | `Before form⏎In form⏎`, placed with the cm (x=82) | `Before form⏎⏎⏎In form` | `# Before form` `# In form` |
| 36 | `/ActualText` | `/Span << /ActualText (REPLACED) >> BDC … (original) Tj … EMC`; `/ActualText <FEFF00660069>` around a `/fi` glyph | `REPLACED`, `fi` (ActualText wins; `TEXT_IGNORE_ACTUALTEXT` would disable) | `REPLACED`, `fi` | layout shows `original` (it re-reads glyphs) |
| 37 | Annotations | PyMuPDF: FreeText annot, sticky Text annot, Highlight, text Widget with value | `Page body text⏎FreeText annotation content⏎Widget value text⏎` — appearance streams included; sticky-note contents and highlight not | `Page body text⏎⏎⏎**FreeText annotation content**⏎⏎# **Widget value text**` | `## Page body text` … |
| 38 | Empty content page | `/Contents` stream of length 0 | `''` | `''` | `''` |
| 39 | Zero-page PDF | valid catalog, `/Kids [] /Count 0` | `page_count 0`, `get_toc() []` | `''` | `IndexError: range object index out of range` |
| 40 | Broken xref offset | valid file with `startxref` corrupted | opens, `is_repaired True`, text intact | normal | normal |
| 41 | Inherited attributes | MediaBox, `/Rotate 90`, Resources only on the Pages node | text extracted; rotation 90 inherited | `''` (rotated page, case 8) | `''` |
| 42 | Encrypted, empty user password | ISO 32000 PDF (`Standard V1 R3 40-bit RC4`) and PyMuPDF AES-256 with `user_pw=""` | opens directly, `is_encrypted False`, `needs_pass 0`, `metadata['encryption']` set | normal | normal |
| 43 | Encrypted, password required | PyMuPDF `save(encryption=PDF_ENCRYPT_AES_256 / AES_128 / RC4_128 / RC4_40, user_pw, owner_pw)` | `needs_pass 1`, `is_encrypted True`, `metadata None`; `load_page` → `ValueError('document closed or encrypted')`; `authenticate` 0/2/4 (03 §2) | `ValueError('document closed or encrypted')` | same |
| 44 | Gap-induced spaces | `[(Hello) -v (World)] TJ`, 10 pt | v ≤ 140 → `HelloWorld`; v ≥ 150 → `Hello World`; v ≥ 800 → two lines `Hello⏎World` (same for Times, Courier, 20 pt) | | |
| 45 | Superscript / subscript | 7 pt `2` raised 4 pt after 11 pt `x`; 7 pt `2` lowered 2.5 pt inside `H2O` | raised span flags 1; lowered span flags 0 | `x <sup>2</sup> +y`, `H2O` | `x<sup>2</sup> +y`, `H2O` |
| 46 | Lone bullet glyph line | `o` alone on a line | `o` | line omitted | |
| 47 | Pipe in table cell | grid table, cell `Pear|x` | `Pear|x` | `|Pear|x|10|0.50|` (unescaped) | same |
| 48 | Tiny text | 1 pt and 2 pt lines | extracted | **kept** (fontsize_limit 3 had no effect) | 2 pt dropped, 8 pt kept (model) |
| 49 | White text on white page | `color=(1,1,1)` | extracted, color `0xffffff` | kept | |
| 50 | Mixed font sizes on one line | 11 pt `small ` + 20 pt `BIG` / 20 pt `BIG2 ` + 11 pt `small2` | one line each | `small BIG` / `# BIG2 small2` (first span decides) | |

Notes for the implementer:

- Cases 5, 6, 17, 32 are MuPDF limitations; leafmark may legitimately produce *better* Unicode
  (per ISO 32000 §9.10 and the AGL rules). Decide per case whether "fidelity" or "correctness"
  wins; record the decision in leafmark's compatibility notes.
- Cases 8–10 (rotation drop) and 20–21 (fake-bold dedup) strongly affect to_markdown output on
  real documents and must be reproduced for fidelity.
