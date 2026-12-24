"""Span-level fidelity of leafmark's get_text("dict") against the installed PyMuPDF.

Lines are paired in order; a line "matches" when its span texts are identical. For matching
lines, span attributes are compared. Black-box: public API and leafmark-dump only.
Usage: .venv-ref/bin/python bench/scripts/dict_fidelity.py [PDF ...] [--max-pages 10] [--show N]
"""
import argparse, collections, json, os, subprocess

DUMP = os.environ.get("LEAFMARK_DUMP", "target/release/leafmark-dump")


def sample(n, k):
    return list(range(n)) if n <= k else sorted({round(i * (n - 1) / (k - 1)) for i in range(k)})


def lines(blocks):
    return [l for b in blocks if b["type"] == 0 for l in b["lines"]]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("pdfs", nargs="*")
    ap.add_argument("--max-pages", type=int, default=10)
    ap.add_argument("--show", type=int, default=0)
    a = ap.parse_args()
    import pymupdf
    pdfs = a.pdfs or sorted(os.path.join("corpus", f) for f in os.listdir("corpus") if f.endswith(".pdf"))
    tot = collections.Counter()
    for pdf in pdfs:
        doc = pymupdf.open(pdf)
        pages = sample(doc.page_count, a.max_pages)
        out = subprocess.run([DUMP, pdf, "--mode", "dict", "--pages", ",".join(map(str, pages))],
                             capture_output=True, text=True, check=True).stdout
        ours = json.loads(out)
        c = collections.Counter()
        shown = 0
        for k, i in enumerate(pages):
            rl, ol = lines(doc[i].get_text("dict")["blocks"]), lines(ours[k]["blocks"])
            c["lines_ref"] += len(rl)
            for x, y in zip(rl, ol):
                xt, yt = [s["text"] for s in x["spans"]], [s["text"] for s in y["spans"]]
                if xt != yt:
                    if shown < a.show:
                        print(f"--- {pdf} p{i}\n  ref {xt[:6]}\n  our {yt[:6]}")
                        shown += 1
                    continue
                c["lines_same"] += 1
                for p, q in zip(x["spans"], y["spans"]):
                    c["spans"] += 1
                    bad = [key for key in ("font", "flags", "char_flags", "color", "alpha") if p[key] != q[key]]
                    if abs(p["size"] - q["size"]) > 0.01: bad.append("size")
                    if abs(p["ascender"] - q["ascender"]) > 0.01 or abs(p["descender"] - q["descender"]) > 0.01: bad.append("ascdesc")
                    if max(abs(u - v) for u, v in zip(p["bbox"], q["bbox"])) > 0.1: bad.append("bbox")
                    if max(abs(u - v) for u, v in zip(p["origin"], q["origin"])) > 0.1: bad.append("origin")
                    for b in bad:
                        c[b] += 1
                    if bad and shown < a.show:
                        print(f"--- {pdf} p{i} {bad} {p['text'][:20]!r} {p['font']}\n  ref", {k: p[k] for k in ('flags', 'char_flags', 'ascender', 'descender', 'bbox')},
                              "\n  our", {k: q[k] for k in ('flags', 'char_flags', 'ascender', 'descender', 'bbox')})
                        shown += 1
        tot += c
        rate = lambda n, d: f"{1 - n / d:.4f}" if d else "-"
        print(f"{os.path.basename(pdf):16s} lines {rate(c['lines_ref'] - c['lines_same'], c['lines_ref'])}  spans {c['spans']:6d}  "
              + "  ".join(f"{k} {rate(c[k], c['spans'])}" for k in ("font", "flags", "char_flags", "size", "ascdesc", "bbox", "origin")))
    rate = lambda n, d: f"{1 - n / d:.4f}" if d else "-"
    print(f"{'TOTAL':16s} lines {rate(tot['lines_ref'] - tot['lines_same'], tot['lines_ref'])}  spans {tot['spans']:6d}  "
          + "  ".join(f"{k} {rate(tot[k], tot['spans'])}" for k in ("font", "flags", "char_flags", "size", "ascdesc", "bbox", "origin")))


if __name__ == "__main__":
    main()
