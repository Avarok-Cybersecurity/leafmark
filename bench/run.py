"""Benchmark harness (docs/design/06-bench.md).

Each cell runs in REPS fresh processes (bench/cell.py); each process warms up on a one-page PDF,
then times one call. One JSON line per cell goes to bench/results/<run>.jsonl, with the machine,
versions, load and, for to_markdown, fidelity against pymupdf4llm-classic from the same run.
Usage: python bench/run.py --corpus corpus --run NAME [--docs a,b] [--cells pkg:workload:threads,...]
"""
from __future__ import annotations

import argparse
import json
import os
import platform
import statistics
import subprocess
import sys
import tempfile
from importlib import metadata
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "scripts"))
from fidelity import score  # noqa: E402

HERE = Path(__file__).resolve().parent
ALL = os.cpu_count() or 1
DEFAULT_CELLS = [
    "pymupdf4llm-classic:to_markdown:1", "pymupdf4llm:to_markdown:1",
    "leafmark:to_markdown:1", f"leafmark:to_markdown:{ALL}", "pdf_oxide:to_markdown:1",
    "pymupdf:get_text_text:1", "leafmark:get_text_text:1", f"leafmark:get_text_text:{ALL}",
    "pymupdf:get_text_words:1", "leafmark:get_text_words:1", f"leafmark:get_text_words:{ALL}",
    "pymupdf:get_text_dict:1", "leafmark:get_text_dict:1", f"leafmark:get_text_dict:{ALL}",
    "pdf_oxide:get_text_text:1",
]
VERSION_OF = {"pymupdf4llm-classic": "pymupdf4llm", "pymupdf4llm": "pymupdf4llm"}


def machine() -> dict:
    def sysctl(key: str) -> str:
        return subprocess.run(["sysctl", "-n", key], capture_output=True, text=True).stdout.strip()
    cpu = sysctl("machdep.cpu.brand_string") if sys.platform == "darwin" else platform.processor()
    ram = int(sysctl("hw.memsize") or 0) // 2**30 if sys.platform == "darwin" else None
    rustc = subprocess.run(["rustc", "--version"], capture_output=True, text=True).stdout.strip()
    return {"cpu": cpu, "cores": ALL, "ram_gb": ram, "os": platform.platform(),
            "python": platform.python_version(), "rustc": rustc}


def load() -> float:
    return round(os.getloadavg()[0], 2)


def run_cell(pkg: str, workload: str, pdf: Path, threads: int, warmup: Path, keep: bool) -> dict:
    cmd = [sys.executable, str(HERE / "cell.py"), pkg, workload, str(pdf), str(threads), str(warmup)]
    if keep:
        cmd.append("--keep-output")
    out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
    return json.loads(out.rsplit("@@CELL@@", 1)[1])


def make_warmup(corpus: Path, tmp: Path) -> Path:
    import pypdf
    w = pypdf.PdfWriter()
    w.add_page(pypdf.PdfReader(corpus / "attention.pdf").pages[0])
    path = tmp / "warmup.pdf"
    w.write(path)
    return path


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus", type=Path, required=True)
    ap.add_argument("--run", required=True)
    ap.add_argument("--docs", default="")
    ap.add_argument("--cells", default=",".join(DEFAULT_CELLS))
    ap.add_argument("--reps", type=int, required=True)
    a = ap.parse_args()
    docs = a.docs.split(",") if a.docs else sorted(p.stem for p in a.corpus.glob("*.pdf"))
    cells = [c.split(":") for c in a.cells.split(",")]
    mach = machine()
    out_path = HERE / "results" / f"{a.run}.jsonl"
    out_path.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp, out_path.open("a") as out:
        warmup = make_warmup(a.corpus, Path(tmp))
        for doc in docs:
            pdf = a.corpus / f"{doc}.pdf"
            reference = None
            for pkg, workload, threads in cells:
                before = load()
                runs, pages = [], None
                for rep in range(a.reps):
                    r = run_cell(pkg, workload, pdf, int(threads), warmup, keep=rep == 0 and workload == "to_markdown")
                    runs.append(round(r["elapsed_s"], 5))
                    pages = r["pages"] if r["pages"] is not None else pages
                line = {"run": a.run, "package": pkg, "version": metadata.version(VERSION_OF.get(pkg, pkg)),
                        "workload": workload, "doc": doc, "threads": int(threads),
                        "median_s": statistics.median(runs), "runs": runs, "load_before": before,
                        "machine": mach}
                if pages is not None:
                    line["pages"] = len(pages)
                    if pkg == "pymupdf4llm-classic":
                        reference = pages
                    if reference is not None:
                        line["fidelity_vs_classic"] = score(reference, pages)
                out.write(json.dumps(line) + "\n")
                out.flush()
                print(f"{doc:12} {pkg:20} {workload:15} t={threads:>2} {line['median_s']:.4f}s", flush=True)


if __name__ == "__main__":
    main()
