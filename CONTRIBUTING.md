# Contributing to leafmark

Thanks for helping. Bug reports with a PDF you are allowed to share, benchmark results from other
machines, and fixes are all welcome.

## Ground rules

- **Clean room.** leafmark is an independent implementation. Do not copy, paraphrase or consult
  the source code of MuPDF, PyMuPDF, pymupdf4llm or any other copyleft PDF library when writing
  code here. Their public documentation and black-box behaviour are fine, as are ISO 32000 and the
  Adobe and OpenType font specifications. If you have read their source recently, say so in the PR
  and limit yourself to tests and documentation.
- **No `unsafe`.** Every library crate has `#![forbid(unsafe_code)]`; CI checks it.
- **Files stay at or under 250 lines.** Split along a real seam.
- **Tests first.** A bug fix starts with a failing test. A new check is shown to fail once
  (break the code, watch the test go red, restore) and the PR says how.
- **Compatibility.** Behaviour follows `docs/spec/` and `docs/COMPAT.md`. A deliberate difference
  from pymupdf4llm or PyMuPDF needs a row in `docs/COMPAT.md` and a named test.
- **Test PDFs.** Only PDFs you made or that carry a licence allowing redistribution. Generated
  PDFs are preferred; the benchmark corpus is fetched, never committed.

## Before you open a pull request

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
bash scripts/guards.sh
```

If you claim a speed-up, include the JSON lines from `bench/results/` for before and after, run
on the same idle machine, with the fidelity columns.

## Licence

leafmark is licensed under either of MIT or Apache-2.0 at your option. Unless you explicitly state
otherwise, any contribution intentionally submitted for inclusion in leafmark by you, as defined
in the Apache-2.0 licence, shall be dual licensed as above, without any additional terms or
conditions.
