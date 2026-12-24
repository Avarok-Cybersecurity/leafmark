"""Fidelity of leafmark's get_text("text") and ("words") against the installed PyMuPDF.

Black-box: calls PyMuPDF's public API and the leafmark-dump binary; prints per-document scores.
Nothing is written outside the scratch directory given by --cache (default target/fidelity).
Usage: .venv-ref/bin/python bench/scripts/text_fidelity.py [PDF ...] [--max-pages 12] [--show N]
"""
import argparse, json, os, subprocess, sys

from rapidfuzz.distance import Levenshtein

DUMP = os.environ.get("LEAFMARK_DUMP", "target/release/leafmark-dump")


def sample(n, k):
    if n <= k:
        return list(range(n))
    return sorted({round(i * (n - 1) / (k - 1)) for i in range(k)})


def ours(pdf, pages, mode):
    out = subprocess.run([DUMP, pdf, "--mode", mode, "--pages", ",".join(map(str, pages))],
                         capture_output=True, text=True, check=True).stdout
    return json.loads(out)


def norm(s):
    return " ".join(s.split())


def iou(a, b):
    ix = max(0, min(a[2], b[2]) - max(a[0], b[0]))
    iy = max(0, min(a[3], b[3]) - max(a[1], b[1]))
    inter = ix * iy
    ua = (a[2] - a[0]) * (a[3] - a[1]) + (b[2] - b[0]) * (b[3] - b[1]) - inter
    return inter / ua if ua > 0 else (1.0 if a[:4] == b[:4] else 0.0)


def word_f1(ref, got):
    by = {}
    for w in got:
        by.setdefault(w[4], []).append(w)
    tp = 0
    for w in ref:
        cands = by.get(w[4], [])
        for i, c in enumerate(cands):
            if iou(w, c) >= 0.5:
                tp += 1
                cands.pop(i)
                break
    p = tp / len(got) if got else 1.0
    r = tp / len(ref) if ref else 1.0
    return 2 * p * r / (p + r) if p + r else 0.0


def show_words(ref, got, n):
    have = {(w[4], tuple(round(x) for x in w[:4])) for w in got}
    miss = [w for w in ref if (w[4], tuple(round(x) for x in w[:4])) not in have][:n]
    for w in miss:
        near = [g for g in got if g[4] == w[4]]
        best = max(near, key=lambda g: iou(w, g), default=None)
        print(f"  word {w[4]!r} ref {[round(x, 2) for x in w[:4]]} ours {best and [round(x, 2) for x in best[:4]]}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("pdfs", nargs="*")
    ap.add_argument("--max-pages", type=int, default=12)
    ap.add_argument("--show", type=int, default=0)
    a = ap.parse_args()
    import pymupdf
    pdfs = a.pdfs or sorted(os.path.join("corpus", f) for f in os.listdir("corpus") if f.endswith(".pdf"))
    tot = []
    for pdf in pdfs:
        doc = pymupdf.open(pdf)
        pages = sample(doc.page_count, a.max_pages)
        texts, words = ours(pdf, pages, "textlist"), ours(pdf, pages, "words")
        cs, raw, wf = [], [], []
        for k, i in enumerate(pages):
            rt = doc[i].get_text("text")
            rw = [list(w) for w in doc[i].get_text("words")]
            cs.append(Levenshtein.normalized_similarity(norm(rt), norm(texts[k])))
            raw.append(Levenshtein.normalized_similarity(rt, texts[k]))
            wf.append(word_f1(rw, words[k]))
            if a.show and (raw[-1] < 0.999 or wf[-1] < 0.99):
                print(f"--- {pdf} p{i} sim {cs[-1]:.4f} raw {raw[-1]:.4f} words {wf[-1]:.4f}")
                show_words(rw, words[k], a.show)
                ops = Levenshtein.opcodes(rt, texts[k])
                shown = 0
                for tag, i1, i2, j1, j2 in ops:
                    if tag != "equal" and shown < a.show:
                        print(f"  {tag}: ref={rt[max(0,i1-15):i2+15]!r} ours={texts[k][max(0,j1-15):j2+15]!r}")
                        shown += 1
        m = lambda v: sum(v) / len(v)
        tot.append((m(cs), m(raw), m(wf)))
        print(f"{os.path.basename(pdf):16s} pages {len(pages):3d}  char {m(cs):.4f}  raw {m(raw):.4f}  wordF1 {m(wf):.4f}")
    print(f"{'AVERAGE':16s}            char {sum(t[0] for t in tot)/len(tot):.4f}  raw {sum(t[1] for t in tot)/len(tot):.4f}  wordF1 {sum(t[2] for t in tot)/len(tot):.4f}")


if __name__ == "__main__":
    sys.exit(main())
