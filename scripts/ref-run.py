"""Black-box reference outputs from the installed pymupdf / pymupdf4llm (run with .venv-ref).

Calls only the public API and writes outputs to a scratch directory (never committed).
Usage: python scripts/ref-run.py OUT_DIR PDF [PDF...] [--modes md,text,words,blocks,dict] [--pages 0,1]
Markdown uses the classic engine (use_layout(False)), the one leafmark reproduces; md-layout
writes the default Layout-engine output for comparison only.
"""
import argparse, json, os, sys


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("pdfs", nargs="+")
    ap.add_argument("--modes", default="md,text,words,blocks,dict")
    ap.add_argument("--pages", default="")
    a = ap.parse_args()
    import pymupdf, pymupdf4llm
    os.makedirs(a.out, exist_ok=True)
    pages = [int(p) for p in a.pages.split(",")] if a.pages else None
    for pdf in a.pdfs:
        stem = os.path.join(a.out, os.path.splitext(os.path.basename(pdf))[0])
        doc = pymupdf.open(pdf)
        sel = pages if pages is not None else list(range(doc.page_count))
        for mode in a.modes.split(","):
            if mode in ("md", "md-layout"):
                pymupdf4llm.use_layout(mode == "md-layout")
                with open(f"{stem}.{mode}", "w") as f:
                    f.write(pymupdf4llm.to_markdown(pdf, pages=pages))
            elif mode == "text":
                with open(f"{stem}.txt", "w") as f:
                    f.write("".join(doc[i].get_text("text") for i in sel))
            else:
                out = [doc[i].get_text(mode) for i in sel]
                with open(f"{stem}.{mode}.json", "w") as f:
                    json.dump(out, f, default=lambda o: o.hex() if isinstance(o, bytes) else list(o), indent=0)
        meta = {"page_count": doc.page_count, "metadata": doc.metadata, "toc": doc.get_toc()}
        with open(f"{stem}.meta.json", "w") as f:
            json.dump(meta, f, indent=1)


if __name__ == "__main__":
    sys.exit(main())
