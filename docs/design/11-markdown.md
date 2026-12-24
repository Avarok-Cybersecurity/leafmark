# 11. Markdown layer: structure and open calibration points

## Structure

`crates/leafmark/src/markdown/` renders pymupdf4llm's classic `to_markdown` (spec 02 Part A)
from the page model; `crates/leafmark/src/tables/` is the ruling-line table finder.

- **Document pass.** `header_source` maps every page to a `SizeHistogram` on the `Executor`,
  merges them (associative, commutative) and builds `IdentifyHeaders` once. Then each selected
  page renders independently (`render_page`, pure) on the executor, and `to_markdown` /
  `to_page_chunks` join the results in selection order. The scan reads every page even when
  `pages` selects a subset (A1.1), so the binding has to extract every page's text for it.
- **Page pass.** It follows the measured shape of the reference: column boxes from the text
  blocks, then each box's raw lines, then Markdown. `layout.rs`: visibility (alpha, background
  colour, margins, table and image areas) → fake-bold de-duplication → span styles (font flags,
  char flags, decoration rules from the vectors, links) → `LineSource` (horizontal lines, their
  non-blank spans) → `column_boxes` (`columns.rs`). `lines.rs`: per box, spans with ≥ 51 % of
  their area inside it, sorted by bottom, joined into one line while bottoms are within 3 pt,
  spans by x; touching spans of equal flags form one run. Then column and table items in
  reading order → emission (`emit.rs`, `writer.rs`). No `String` is built per span; one scratch
  line buffer is reused per page. `convert::column_boxes` / `leafmark-dump --mode columns`
  print the boxes for comparison with the reference's `column_boxes`.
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
| Column boxes (A10) | blocks sorted by (top, left); a block joins the first box it overlaps horizontally when the grown box overlaps no other box, no block still to come and no table; then horizontally overlapping boxes merge while their union covers nothing else; a block's box includes its blank spans, a block of only blank characters is none. Agreement with the reference's `column_boxes` on 180 sampled pages: 105 | `columns.rs` |
| Raw lines | span in a box when ≥ 51 % of its area is; lines joined while bottoms are within 3 pt; touching (gap < 0.1 em) spans with equal flags form one run, whatever the font; separate runs get one space | `lines.rs`, `line_source.rs` |
| Header level | the line's largest run decides, a run counting with its first span's size (bahdanau's small caps) | `classify.rs` |
| List indent | `round_half_even(dx / w)` spaces before the marker in the raw line (dx: offset from the box, w: mean character width of the line), halved by A2.7's pair pass; a later span starting with a bullet and a space becomes a marker at that indent. 702 probe lines, no miss | `classify::indent`, `inline.rs` |
| Region separators | column change (next region starts above the previous bottom) `⏎⏎⏎⏎`, stacked `⏎⏎⏎` | `blank_lines::between_regions` |
| Header joining (A1.7) | consecutive header lines of one level join, also across blocks (corpus), not across regions | `emit::write_line` |
| Body size ties | the smaller size wins | `SizeHistogram::body_size` |
| `fontsize_limit` | spans below it are left out of the header scan only; text is never dropped (A9, edge case 48) | `SizeHistogram::from_page` |
| `TocHeaders` match | span text, whitespace-collapsed, exact and case-sensitive, on the entry's page | `toc::normalise` |
| Style runs (A3.9/A3.10) | a run (touching spans of equal flags) is styled by its first span; whitespace at a run's ends stays outside its markers; separate runs get one space unless whitespace is already there, except before an unstyled run starting with `,` | `inline.rs` |
| Marker order | `<sup>` outermost, then `**`, `_`, `~~`, `<u>`, `` ` ``, link innermost | `inline::MARKERS` |
| `[` lines | a body line starting with `[` is preceded by a blank line (probe and corpus) | `blank_lines::opens_bracket_paragraph` |
| Decorations | a horizontal rule covering ≥ half a span, d = rule − baseline: 0 ≤ d < 2·descender underlines, −0.8·ascender ≤ d < 0 strikes, −ascender ≤ d < −0.8·ascender underlines (swept over three fonts and two sizes) | `style::decoration` |
| Fake bold | same text, same size, origins within 1 pt horizontally and 0.5 pt vertically | `visibility::FAKE_BOLD_*` |
| Margins | a span takes part when its box overlaps the cropped page | `visibility::inside_clip` |
| Background | a filled path covering the page to within 1 pt; text of that colour and fills of it are ignored | `graphics::background_color` |
| Images (A7.4) | text whose box centre lies in an image larger than the size limit is dropped; not with `ignore_images` | `graphics::image_areas` |
| Graphics clusters | non-table, non-background drawings within 3 pt joined; kept when larger than `image_size_limit` in both dimensions | `graphics::graphics_clusters` |
| Tables | a group of crossing rules is closed by its bounding box (tables ruled only inside); ≥ 2 rows, ≥ 2 columns and some text, else no table; strict mode takes fill-only rectangles only when ≤ 3 pt thick; external header when the first row has a column-spanning cell and a line sits within one line height above; spanning cells repeat across columns, not rows; HTML uses the grid's own first row (second row too when the first spans), `colspan` only | `tables/settings.rs`, `tables/extract.rs`, `tables/render.rs` |

## Fidelity against the brief's targets

`bench/scripts/md_fidelity.py` (15 corpus documents, up to 60 pages each), corpus averages:

| Metric | Target | Met | Why not yet |
|---|---|---|---|
| char similarity | 0.97 | 0.939 | adam (0.77), vit (0.88), fips197 (0.91), resnet: equation and figure pages. The reference drops text inside some vector-graphics clusters (a filled area with another drawing touching it; two side-by-side boxes do not) and its column boxes are aligned in x afterwards; neither rule is pinned down. Extraction also splits some blocks MuPDF keeps whole (sp800-63b p37: a bullet line taller than the next). |
| reading order | 0.97 | 0.947 | the same pages: 75 of 180 sampled pages still differ in column boxes. The reference keeps some stacked boxes apart that our merge pass joins (attention p3), and places tables after the text when they overlap it vertically. |
| headings P/R | 0.90 | 0.980 / 0.974 | met |
| lists P/R | 0.90 | 0.827 / 0.807 | adam (0.25 / 0.14) and bahdanau (recall 0.07): bullets made of math glyphs on equation lines, whose line grouping differs (above); gpt4 precision 0.61 from figure text the reference drops. |
| table cell F1 | 0.90 | 0.691 | gpt4 (0.20), bert (0.24), adam: grids found in figures (rounded boxes, plots) that the reference does not output, because it drops the figure as graphics; same cause as the first row. |
| tables matched | 0.90 | 0.984 | met |

## Seen in the reference, not reproduced yet

- Lines of one block whose boxes chain vertically through tall or raised spans (a `√`, math
  sub/superscripts) are merged into one line, spans interleaved by x
  (`queries and keys of dimensionquery with all keys…`).
- Same-baseline single-line blocks side by side (figure labels) are joined into one line,
  where multi-line columns are not.
- A run boundary between two same-flag spans in different math fonts (`_gt_ _⊙_ _gt_`) while
  `_ht_` (CMMI10 + CMMI7) merges (probably a gap ≥ 0.1 em).
- Blank lines around a table that is first or last on the page (`|…|⏎⏎⏎body` when first;
  `before⏎⏎⏎⏎⏎|…|⏎⏎⏎` when last), and a table overlapping text vertically printed after it.
- A lone bullet span later in a line (`value •`) ends the line with one blank line fewer.
- A blank line inside a block before a line starting with an italic `‡` footnote mark.
- A bullet in its own span sometimes printed as ` - ` (leading space) on the corpus (BERT), not
  in a probe.
- Code-fence closing with a blank line before ```` ``` ```` and mono lines keeping leading spaces
  on the corpus (author e-mails in the attention paper), unlike the probe in A5.2.
- The author-grid order on the attention paper's first page.
