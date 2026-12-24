"""Phase 0 recon: one timing per document for the reference packages (not the published bench)."""
import glob, json, os, sys, time
import pymupdf, pymupdf4llm

def t(fn):
    s = time.perf_counter(); out = fn(); return time.perf_counter() - s, out

for f in sorted(glob.glob(sys.argv[1] + "/*.pdf")):
    name = os.path.basename(f)[:-4]
    def text():
        d = pymupdf.open(f); return sum(len(p.get_text("text")) for p in d)
    def dct():
        d = pymupdf.open(f); return sum(len(p.get_text("dict")["blocks"]) for p in d)
    tt, n = t(text); td, _ = t(dct)
    tm, md = t(lambda: pymupdf4llm.to_markdown(f))
    pages = pymupdf.open(f).page_count
    print(json.dumps({"doc": name, "pages": pages, "get_text_s": round(tt, 3), "dict_s": round(td, 3),
                      "to_markdown_s": round(tm, 2), "md_chars": len(md), "text_chars": n}), flush=True)
