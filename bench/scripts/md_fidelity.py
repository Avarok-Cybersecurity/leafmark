"""Markdown fidelity of leafmark against pymupdf4llm's classic engine, document by document.

Black-box: the reference comes from pymupdf4llm's public API (`use_layout(False)`,
`to_markdown(pdf, pages=..., page_chunks=True)`), cached under --cache; leafmark's from
`leafmark-dump --mode chunks`. Both scan the whole document for headers, whatever the sample.
Metrics are `fidelity.score`'s. With --gate FILE.toml, exits 1 when a corpus average is below
its threshold.
Usage: .venv-ref/bin/python bench/scripts/md_fidelity.py [PDF ...] [--max-pages 60]
"""
import argparse, hashlib, json, os, subprocess, sys, tomllib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fidelity import score  # noqa: E402

DUMP = os.environ.get("LEAFMARK_DUMP", "target/release/leafmark-dump")
COLS = ["char_similarity", "reading_order", "headings_p", "headings_r", "lists_p", "lists_r",
        "table_cells_f1"]


def sample(n, k):
    if n <= k:
        return list(range(n))
    return sorted({round(i * (n - 1) / (k - 1)) for i in range(k)})


def reference(pdf, pages, cache):
    key = hashlib.sha1(f"{os.path.abspath(pdf)}:{pages}".encode()).hexdigest()[:12]
    path = os.path.join(cache, f"{os.path.basename(pdf)}.{key}.json")
    if os.path.exists(path):
        with open(path) as f:
            return json.load(f)
    import pymupdf4llm
    pymupdf4llm.use_layout(False)
    texts = [c["text"] for c in pymupdf4llm.to_markdown(pdf, pages=pages, page_chunks=True)]
    os.makedirs(cache, exist_ok=True)
    with open(path, "w") as f:
        json.dump(texts, f)
    return texts


def ours(pdf, pages):
    out = subprocess.run([DUMP, pdf, "--mode", "chunks", "--pages", ",".join(map(str, pages))],
                         capture_output=True, text=True, check=True).stdout
    return json.loads(out)


def corpus_average(rows):
    avg = {c: sum(r[c] for r in rows) / len(rows) for c in COLS if c != "table_cells_f1"}
    with_tables = [r for r in rows if r["tables_ref"] or r["tables_ours"]]
    avg["table_cells_f1"] = (sum(r["table_cells_f1"] for r in with_tables) / len(with_tables)
                             if with_tables else 1.0)
    ref = sum(r["tables_ref"] for r in rows)
    avg["tables_matched"] = sum(r["tables_matched"] for r in rows) / ref if ref else 1.0
    return avg


def gate(avg, path):
    with open(path, "rb") as f:
        thresholds = tomllib.load(f)["thresholds"]
    failed = [f"{k} {avg[k]:.4f} < {v}" for k, v in thresholds.items() if avg[k] < v]
    for line in failed:
        print(f"GATE FAIL: {line}")
    print("GATE OK" if not failed else f"GATE: {len(failed)} metric(s) below threshold")
    return 1 if failed else 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("pdfs", nargs="*")
    ap.add_argument("--max-pages", type=int, default=60)
    ap.add_argument("--cache", default="target/md-fidelity")
    ap.add_argument("--gate")
    a = ap.parse_args()
    import pymupdf
    pdfs = a.pdfs or sorted(os.path.join("corpus", f) for f in os.listdir("corpus") if f.endswith(".pdf"))
    rows = []
    hdr = "".join(f"{c[:9]:>10s}" for c in COLS)
    print(f"{'document':14s} pages{hdr}  tables ref/ours/matched")
    for pdf in pdfs:
        with pymupdf.open(pdf) as doc:
            pages = sample(doc.page_count, a.max_pages)
        ref, got = reference(pdf, pages, a.cache), ours(pdf, pages)
        for k, p in enumerate(pages):
            with open(os.path.join(a.cache, f"{os.path.basename(pdf)}.p{p}.ref.md"), "w") as f:
                f.write(ref[k])
            with open(os.path.join(a.cache, f"{os.path.basename(pdf)}.p{p}.ours.md"), "w") as f:
                f.write(got[k])
        s = score(ref, got)
        rows.append(s)
        vals = "".join(f"{s[c]:10.4f}" for c in COLS)
        name = os.path.splitext(os.path.basename(pdf))[0]
        print(f"{name:14s} {len(pages):5d}{vals}  {s['tables_ref']}/{s['tables_ours']}/{s['tables_matched']}",
              flush=True)
    avg = corpus_average(rows)
    print(f"{'AVERAGE':14s} {'':5s}" + "".join(f"{avg[c]:10.4f}" for c in COLS)
          + f"  matched {avg['tables_matched']:.4f}")
    return gate(avg, a.gate) if a.gate else 0


if __name__ == "__main__":
    sys.exit(main())
