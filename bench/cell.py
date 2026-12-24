"""One benchmark cell in a fresh process: warm up on a one-page call, then time one call.

Prints one JSON object: {"elapsed_s": float, "pages": [per-page output strings] | null}.
Usage: python cell.py PACKAGE WORKLOAD PDF THREADS WARMUP_PDF [--keep-output]
"""
import json
import sys
import time


def pymupdf4llm_md(pdf, threads, classic):
    import pymupdf4llm
    pymupdf4llm.use_layout(not classic)
    chunks = pymupdf4llm.to_markdown(pdf, page_chunks=True)
    return [c["text"] for c in chunks]


def leafmark_md(pdf, threads):
    import leafmark
    return [c["text"] for c in leafmark.to_markdown(pdf, page_chunks=True, threads=threads)]


def oxide_md(pdf, threads):
    import pdf_oxide
    d = pdf_oxide.PdfDocument(pdf)
    return [d.to_markdown(i) for i in range(d.page_count())]


def pymupdf_text(mode):
    def run(pdf, threads):
        import pymupdf
        d = pymupdf.open(pdf)
        return [json.dumps(p.get_text(mode), default=list) if mode != "text" else p.get_text(mode) for p in d]
    return run


def leafmark_text(mode):
    def run(pdf, threads):
        import leafmark
        out = leafmark.open(pdf).get_text_pages(mode, threads=threads)
        return [json.dumps(p, default=list) if mode != "text" else p for p in out]
    return run


def oxide_text(pdf, threads):
    import pdf_oxide
    d = pdf_oxide.PdfDocument(pdf)
    return [d.extract_text(i) for i in range(d.page_count())]


def pypdf_text(pdf, threads):
    import pypdf
    return [p.extract_text() for p in pypdf.PdfReader(pdf).pages]


CELLS = {
    ("pymupdf4llm", "to_markdown"): lambda p, t: pymupdf4llm_md(p, t, classic=False),
    ("pymupdf4llm-classic", "to_markdown"): lambda p, t: pymupdf4llm_md(p, t, classic=True),
    ("leafmark", "to_markdown"): leafmark_md,
    ("pdf_oxide", "to_markdown"): oxide_md,
    ("pdf_oxide", "get_text_text"): oxide_text,
    ("pypdf", "get_text_text"): pypdf_text,
}
for _mode in ("text", "words", "dict"):
    CELLS[("pymupdf", f"get_text_{_mode}")] = pymupdf_text(_mode)
    CELLS[("leafmark", f"get_text_{_mode}")] = leafmark_text(_mode)


def main():
    package, workload, pdf, threads, warmup = sys.argv[1:6]
    keep = "--keep-output" in sys.argv
    fn = CELLS[(package, workload)]
    fn(warmup, int(threads))
    start = time.perf_counter()
    pages = fn(pdf, int(threads))
    elapsed = time.perf_counter() - start
    sys.stdout.write("\n@@CELL@@" + json.dumps({"elapsed_s": elapsed, "pages": pages if keep else None}) + "\n")


if __name__ == "__main__":
    main()
