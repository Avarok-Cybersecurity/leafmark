# leafmark: design

leafmark is a pure-Rust PDF text and structure extractor. Its Python package is a drop-in for
**pymupdf4llm 2.3** (`to_markdown`) and for the text-extraction surface of **PyMuPDF 2.3**
(`open`, `page_count`, `metadata`, `get_toc`, `Page.get_text("text" | "blocks" | "words" | "dict")`).
The same core ships as a Rust crate and as a WebAssembly build for browsers and Node.

It is an independent implementation written from a clean-room behavioural specification
(`docs/spec/`, written by a separate agent from public documentation and black-box runs) and from
ISO 32000-1, the Adobe font and glyph-list specifications and the OpenType specification; see
`NOTICE`. No code of MuPDF, PyMuPDF or pymupdf4llm was read or used.

## Chapters

1. [Interface](design/01-interface.md): the surface matched, per ecosystem, and every place where
   matching exactly is questionable, with the choice made. Item by item: [COMPAT.md](COMPAT.md).
2. [Architecture](design/02-architecture.md): crates, SBIO layering, the page pipeline, the data
   model, the `unsafe` policy, the dependency policy.
3. [Where the speed comes from](design/03-speed.md): recon numbers, mechanisms, predicted
   numbers, the single-thread rule, the stopping rule.
4. [Proof plan](design/05-proof.md): unit and property tests, fuzzing, the concurrency model,
   differential tests and the fidelity metrics.
5. [Benchmark method](design/06-bench.md): contenders, corpus, workloads, harness, outputs.
6. [Future work: rendering](design/09-rendering.md): `get_pixmap` in phase 2.
