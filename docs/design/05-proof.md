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
CI job `upstream-suite` (`scripts/upstream-suite/run.py`) runs PyMuPDF's own test suite (AGPL),
unmodified, against leafmark. The release tarball for tag `2.3` is downloaded into a temporary
directory, checked against the sha256 in `pin.json`, and never committed or read. `shim/` makes
`import pymupdf` / `fitz` / `pymupdf4llm` resolve to leafmark; the runner refuses an interpreter in
which the real packages are importable, before and after the run. The suite's conftest
pip-installs its own test dependencies; `requirements.txt` pins them (via `PIP_CONSTRAINT`).
pytest's output is discarded: a plugin (`plugin/leafmark_record.py`) records only each test's
node id, outcome and exception class name. A failure of class `AttributeError`,
`NotImplementedError`, `ImportError` or `ModuleNotFoundError` is out of scope (the test uses a
member COMPAT.md lists as not provided). Every other failure is in scope and must be listed,
with its class, in `known-differences.json`; the job fails on an unlisted one, and on a listed
one that no longer fails that way, so the list only shrinks. Negative controls: removing the
listed entry, or adding one that does not fail, each turns the job red.

Result at 2.3 (a collection error counts once for its whole file):

| | Tests |
|---|---|
| Total | 543 |
| Passed | 0 |
| Skipped by the suite | 0 |
| Out of scope: `AttributeError` | 535 |
| Out of scope: `ImportError` | 4 |
| Out of scope: `ModuleNotFoundError` | 3 |
| In scope, failing (listed) | 1 (`FileDataError`, a non-PDF input) |

No test reaches leafmark's behaviour yet: a fixture the whole suite uses reads `pymupdf.TOOLS`,
MuPDF's tool settings, which leafmark does not provide (observed as the name looked up on the
shim, not from the suite's source). The same run on the real pymupdf 2.3 passes 676 of 689; its
13 failures are environment-dependent. pymupdf4llm 2.3 is released as a wheel only, with no tests in it.

## Negative controls
Every new check is shown to fail once: break the code, watch the check go red, restore, and
record it in the PR description.
