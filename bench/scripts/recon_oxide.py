"""Phase 0 recon: pdf_oxide timings, one run per document (not the published bench)."""
import json, os, sys, time
import pdf_oxide
for f in sys.argv[1:]:
    s = time.perf_counter(); d = pdf_oxide.PdfDocument(f); n = d.page_count()
    txt = sum(len(d.extract_text(i)) for i in range(n)); tt = time.perf_counter() - s
    s = time.perf_counter(); d = pdf_oxide.PdfDocument(f); md = d.to_markdown_all(); tm = time.perf_counter() - s
    print(json.dumps({"doc": os.path.basename(f)[:-4], "pages": n, "text_s": round(tt, 3), "md_s": round(tm, 3), "md_chars": len(md), "text_chars": txt}), flush=True)
