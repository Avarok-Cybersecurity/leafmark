# 4. Proof plan

## Tests on the pure core
- Unit tests per module: lexer tokens, number parsing, text-matrix arithmetic, each encoding
  table, ToUnicode `bfchar`/`bfrange` (single, array and ligature targets), `/W` arrays,
  span/line/block grouping, each Markdown rule from spec 02.
- Generated PDFs: a small test-only writer (`tests/support/pdfgen.rs`, dev-dependency side only)
  builds PDFs that pin one behaviour each (ligatures, rotation, Type3, Identity-H, invisible text,
  encryption revisions 2–6). Never test-only code in production paths.
- Property tests (proptest): the lexer never panics and round-trips numbers and strings;
  CMap parsing never panics; grouping is invariant under the executor (sequential vs parallel
  outputs byte-identical); `text` output equals the concatenation of `dict` spans in order.

## Fuzzing
cargo-fuzz targets: `open` (whole document), `content_lexer`, `cmap`, `font_simple`,
`to_markdown` (bounded page count). CI runs each for 60 s on PRs; corpus seeded from the
generated PDFs. Every parser is behind a fuzz target before release.

## Concurrency
The only shared mutable state is the font cache (write-once slots). A loom model
(`tests/loom_font_cache.rs`, `--cfg loom`) checks two threads racing to initialise the same
slot: both observe one value, no deadlock. Sequential-versus-parallel identity is tested on the
whole corpus subset in CI.

## Differential tests against the target (black-box)
CI job `differential`: installs pymupdf 2.3 and pymupdf4llm 2.3 from PyPI at job time, fetches a
pinned subset of the public corpus (`bench/corpus.tsv`), runs both, and scores fidelity with
`bench/scripts/fidelity.py`. Thresholds are committed in `bench/fidelity-gate.toml`; the job fails
below them. The target's outputs are never committed.

### Fidelity metrics (never report speed without them)
| Metric | Definition |
|---|---|
| Character similarity | 1 − normalised Levenshtein distance between whitespace-normalised outputs, per page, page-weighted |
| Reading order | longest-common-subsequence ratio over word sequences |
| Headings | precision / recall of (level, normalised text) heading lines |
| Tables | count match and cell-text F1 over pipe tables |
| Lists | precision / recall of list-item lines |
| `get_text("words")` | word F1 with bbox IoU ≥ 0.5 |

## The target's own suite
PyMuPDF's test suite (AGPL) is fetched at the pinned tag in CI and run against leafmark's
`pymupdf`-compatible module; never committed, never read. Tests that fail with `AttributeError`
or `NotImplementedError` on a member outside the supported surface are counted as out of scope
by exception type, not by reading them; every other failure fails the job. The counts (pass, out
of scope, fail) go in COMPAT.md and the README badge. pymupdf4llm's tests, if its sdist ships
any, are run the same way.

## Negative controls
Every new check is shown to fail once: break the code, watch the check go red, restore, and
record it in the PR description.
