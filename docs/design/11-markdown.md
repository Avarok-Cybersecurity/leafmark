# 11. Markdown layer: structure and open calibration points

## Structure

`crates/leafmark/src/markdown/` renders pymupdf4llm's classic `to_markdown` (spec 02 Part A)
from the page model; `crates/leafmark/src/tables/` is the ruling-line table finder.

- **Document pass.** `header_source` maps every page to a `SizeHistogram` on the `Executor`,
  merges them (associative, commutative) and builds `IdentifyHeaders` once. Then each selected
  page renders independently (`render_page`, pure) on the executor, and `to_markdown` /
  `to_page_chunks` join the results in selection order. The scan reads every page even when
  `pages` selects a subset (A1.1), so the binding has to extract every page's text for it.
- **Page pass.** visibility (alpha, background colour, margins, table and image areas) →
  fake-bold de-duplication → span styles (font flags, char flags, decoration rules from the
  vectors, links) → output lines as index ranges of span pieces (horizontal lines only,
  same-baseline joins, dehyphenation) → reading-order items (blocks and tables) → regions →
  emission. No `String` is built per span; one scratch line buffer is reused per page.
- **Options.** Every classic default is in `Options::default` and nowhere else. Image writing
  and embedding return `Error::Unsupported` (they need rendering, phase 2).
- **Characters.** Ligatures and Arabic presentation forms are decomposed from a table generated
  from the Unicode Character Database (`presentation.rs`); CID/GID fallbacks become U+FFFD unless
  `use_glyphs`.

## Calibration method

`scripts/dict-to-tsv.py` turns the reference's `get_text("dict")` (from `scripts/ref-run.py`)
into a TSV page dump; the ignored test `tests/md_calibrate.rs` renders it, and the result is
diffed against the reference Markdown in a scratch directory. This isolates the Markdown layer
from extraction differences. It has no vector graphics, so tables and vector decorations are
not compared. First-pass similarity (difflib ratio, characters / lines): attention p0–3
0.962 / 0.815, BERT p0–2 0.970 / 0.831, Adam p0–2 0.826 / 0.681, FIPS 197 p0–2 0.988 / 0.972.

## Open choices

Each is one named function or constant, so it can be recalibrated alone.

| Point | Current choice | Where |
|---|---|---|
| Blank lines | pad to n newlines: same block 1, new block 2, large gap 3 (between blocks, once body text was emitted in the region, measured on the first visual line), after a header 2, bullet 2, table: pad 2 before, append `⏎⏎⏎` after, region end 2, page end +1 | `blank_lines.rs` |
| Regions (A10) | vertical chains: join the region whose bottom item overlaps horizontally within 3 line heights; an item overlapping several bottoms, or a column item under a much wider item (> 25 % of its width beyond it), starts a region; a region overlapping its predecessor vertically and lying entirely left of it goes first | `regions.rs` |
| Region separators | column change (next region starts above the previous bottom) `⏎⏎⏎⏎`, stacked `⏎⏎⏎` | `blank_lines::between_regions` |
| Same-baseline join (A2.2) | baselines within 0.2 × the smaller line height, same block only | `lines::SAME_BASELINE` |
| Header joining (A1.7) | consecutive header lines of one level join, also across blocks (corpus), not across regions | `emit::write_line` |
| Body size ties | the smaller size wins | `SizeHistogram::body_size` |
| `fontsize_limit` | spans below it are left out of the header scan only; text is never dropped (A9, edge case 48) | `SizeHistogram::from_page` |
| `TocHeaders` match | span text, whitespace-collapsed, exact and case-sensitive, on the entry's page | `toc::normalise` |
| Style runs (A3.9/A3.10) | adjacent spans with equal markup and link merge; whitespace at a run's ends stays outside its markers; a space is inserted at a markup change without whitespace, except before an unstyled run starting with `,` | `inline.rs` |
| Marker order | `<sup>` outermost, then `**`, `_`, `~~`, `<u>`, `` ` ``, link innermost | `inline::MARKERS` |
| `[` lines | a body line starting with `[` is preceded by a blank line (probe and corpus) | `blank_lines::opens_bracket_paragraph` |
| Decorations | a horizontal rule covering ≥ half a span: −0.05…+0.25 em around the baseline underlines, −0.45…−0.15 em strikes | `style::decoration` |
| Fake bold | same text, same size, origins within 1 pt horizontally and 0.5 pt vertically | `visibility::FAKE_BOLD_*` |
| Margins | a span takes part when its box overlaps the cropped page | `visibility::inside_clip` |
| Background | a filled path covering the page to within 1 pt; text of that colour and fills of it are ignored | `graphics::background_color` |
| Images (A7.4) | text whose box centre lies in an image larger than the size limit is dropped; not with `ignore_images` | `graphics::image_areas` |
| Graphics clusters | non-table, non-background drawings within 3 pt joined; kept when larger than `image_size_limit` in both dimensions | `graphics::graphics_clusters` |
| Tables | ≥ 2 cells; strict mode takes fill-only rectangles only when ≤ 3 pt thick; external header when the first row has a column-spanning cell and a line sits within one line height above; spanning cells repeat across columns, not rows; HTML uses the grid's own first row (second row too when the first spans), `colspan` only | `tables/settings.rs`, `tables/extract.rs`, `tables/render.rs` |

## Seen in the reference, not reproduced yet

- Lines of one block whose boxes chain vertically through tall or raised spans (a `√`, math
  sub/superscripts) are merged into one line, spans interleaved by x
  (`queries and keys of dimensionquery with all keys…`).
- Same-baseline single-line blocks side by side (figure labels) are joined into one line,
  where multi-line columns are not.
- A run boundary between two same-flag spans in different math fonts (`_gt_ _⊙_ _gt_`) while
  `_ht_` (CMMI10 + CMMI7) merges.
- A blank line inside a block before a line starting with an italic `‡` footnote mark.
- A bullet in its own span sometimes printed as ` - ` (leading space) on the corpus (BERT), not
  in a probe.
- Code-fence closing with a blank line before ```` ``` ```` and mono lines keeping leading spaces
  on the corpus (author e-mails in the attention paper), unlike the probe in A5.2.
- The author-grid order on the attention paper's first page.
