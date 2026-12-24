"""Run PyMuPDF's own test suite, unmodified, against leafmark (black-box, clean room).

Downloads the release tarball pinned in pin.json (tag and sha256) into a temporary directory,
puts shim/ (pymupdf, fitz, pymupdf4llm -> leafmark) and plugin/ on PYTHONPATH, runs the tests
directory with the recording plugin (requirements.txt pins what the suite's conftest installs,
through PIP_CONSTRAINT), and writes a JSON summary. pytest's own output is discarded:
only node ids, outcomes and exception class names leave the run (see plugin/leafmark_record.py).

Exit 1 if an in-scope failure is not in known-differences.json, or a listed one changed.

Usage: python scripts/upstream-suite/run.py --out SUMMARY.json [--tarball FILE] [--write-known]
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
from pathlib import Path
from typing import TypedDict

from summarize import Record, compare, in_scope_failures, summarize

HERE = Path(__file__).resolve().parent
KNOWN = HERE / "known-differences.json"
# The suite's conftest pip-installs its test dependencies with --upgrade; this pins them.
REQUIREMENTS = HERE / "requirements.txt"
SHIMMED = ("pymupdf", "fitz", "pymupdf4llm")


class Pin(TypedDict):
    repo: str
    tag: str
    url: str
    sha256: str
    tests_dir: str
    timeout_seconds: int


def load_pin() -> Pin:
    with open(HERE / "pin.json", encoding="utf-8") as fh:
        pin: Pin = json.load(fh)
    return pin


def check_environment() -> None:
    """The real packages must not be importable, or the run would silently test them."""
    importlib.invalidate_caches()
    if importlib.util.find_spec("leafmark") is None:
        sys.exit("leafmark is not installed in this interpreter")
    for name in SHIMMED:
        if importlib.util.find_spec(name) is not None:
            sys.exit(f"'{name}' is importable without the shim: use a venv with only leafmark")


def fetch(pin: Pin, tarball: Path | None, into: Path) -> Path:
    archive = into / "upstream.tar.gz"
    if tarball is None:
        with urllib.request.urlopen(pin["url"], timeout=120) as response:
            archive.write_bytes(response.read())
    else:
        archive.write_bytes(tarball.read_bytes())
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    if digest != pin["sha256"]:
        sys.exit(f"sha256 mismatch for {pin['repo']} {pin['tag']}: got {digest}")
    root = into / "src"
    with tarfile.open(archive) as tar:
        tar.extractall(root, filter="data")
    (top,) = list(root.iterdir())
    return top


def run_suite(pin: Pin, source: Path, record: Path) -> list[Record]:
    env = dict(os.environ)
    paths = [str(HERE / "shim"), str(HERE / "plugin")]
    if env.get("PYTHONPATH"):
        paths.append(env["PYTHONPATH"])
    env["PYTHONPATH"] = os.pathsep.join(paths)
    env["LEAFMARK_RECORD_OUT"] = str(record)
    env["PIP_CONSTRAINT"] = str(REQUIREMENTS)
    command = [
        sys.executable, "-m", "pytest", pin["tests_dir"],
        "--tb=no", "-q", "-rN", "-p", "no:cacheprovider", "-p", "no:xdist",
        "-p", "leafmark_record", "--continue-on-collection-errors",
    ]
    status = subprocess.run(
        command, cwd=source, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL, timeout=pin["timeout_seconds"], check=False,
    ).returncode
    if not record.exists():
        sys.exit(f"pytest exited {status} without writing results (internal or usage error)")
    with open(record, encoding="utf-8") as fh:
        data = json.load(fh)
    if data["exitstatus"] not in (0, 1) or status not in (0, 1):
        sys.exit(f"pytest did not complete the run (exit status {status})")
    records: list[Record] = data["tests"]
    return records


def load_known() -> dict[str, str]:
    with open(KNOWN, encoding="utf-8") as fh:
        known: dict[str, str] = json.load(fh)["tests"]
    return known


def write_known(failures: dict[str, str], pin: Pin) -> None:
    body = {
        "about": f"In-scope failures of {pin['repo']} {pin['tag']}'s suite on leafmark: "
        "node id -> exception class. Written by run.py --write-known; the list only shrinks.",
        "tests": dict(sorted(failures.items())),
    }
    KNOWN.write_text(json.dumps(body, indent=1) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, required=True, help="summary JSON to write")
    parser.add_argument("--tarball", type=Path, help="a downloaded copy (still hash-checked)")
    parser.add_argument("--write-known", action="store_true", help="rewrite the known list")
    args = parser.parse_args()
    pin = load_pin()
    check_environment()
    with tempfile.TemporaryDirectory(prefix="leafmark-upstream-") as tmp:
        work = Path(tmp)
        records = run_suite(pin, fetch(pin, args.tarball, work), work / "record.json")
    check_environment()
    summary = summarize(records)
    args.out.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    counts = {k: v for k, v in summary.items() if isinstance(v, int)}
    print(json.dumps(counts))
    for name, ids in summary["out_of_scope_by_exception"].items():
        print(f"out of scope, {name}: {len(ids)}")
    failures = in_scope_failures(summary)
    if args.write_known:
        write_known(failures, pin)
        print(f"wrote {len(failures)} entries to {KNOWN.name}")
        return 0
    problems = compare(failures, load_known())
    for problem in problems:
        print(f"::error::{problem}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
