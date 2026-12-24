# 6. Future work: rendering (phase 2)

Not in the MVP. `Page.get_pixmap(matrix=, dpi=, clip=, alpha=)` and `Pixmap.save/tobytes` are
the PyMuPDF members most used after text. The plan:
- Reuse the document, page and font layers unchanged; add a paint path over the same
  interpreter (fills, strokes, images, shading, glyph outlines from ttf-parser / CFF / Type1).
- Evaluate `hayro` (Apache-2.0 OR MIT, a pure-Rust PDF renderer over the same syntax crate) as
  the rasteriser before writing our own; the speed thesis there is tile-parallel rasterisation.
- Image codecs (DCT, JPX, JBIG2, CCITT) via hayro-syntax's `images` feature, off in the MVP.
- Gate: pixel fidelity (PSNR ≥ 40 dB vs PyMuPDF on the corpus) and ≥ 2× single-threaded.
