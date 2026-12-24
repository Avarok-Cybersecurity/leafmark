"""Fidelity of one Markdown (or text) output against a reference, page by page.

Metrics (docs/design/05-proof.md): character similarity (1 - normalised Levenshtein over
whitespace-normalised text), reading order (LCS ratio over word sequences), headings, lists and
tables (precision / recall / F1). Inputs are lists of per-page strings.
"""
from __future__ import annotations

import re
from collections import Counter
from dataclasses import dataclass

from rapidfuzz.distance import LCSseq, Levenshtein

_WS = re.compile(r"\s+")
_HEADING = re.compile(r"^(#{1,6}) +(.*)$")
_LIST = re.compile(r"^\s*(?:[-*+]|\d+[.)])\s+(.*)$")
_MARKUP = re.compile(r"[*_`]+|</?(?:sup|u|br)>|~~")


def normalise(text: str) -> str:
    return _WS.sub(" ", text).strip()


def plain(text: str) -> str:
    return normalise(_MARKUP.sub("", text))


@dataclass(frozen=True)
class Prf:
    tp: int
    ref: int
    ours: int

    @property
    def precision(self) -> float:
        return 1.0 if self.ours == 0 else self.tp / self.ours

    @property
    def recall(self) -> float:
        return 1.0 if self.ref == 0 else self.tp / self.ref

    @property
    def f1(self) -> float:
        p, r = self.precision, self.recall
        return 0.0 if p + r == 0 else 2 * p * r / (p + r)


def prf(ref: Counter, ours: Counter) -> Prf:
    return Prf(sum((ref & ours).values()), sum(ref.values()), sum(ours.values()))


def headings(page: str) -> Counter:
    out: Counter = Counter()
    for line in page.splitlines():
        m = _HEADING.match(line)
        if m:
            out[(len(m.group(1)), plain(m.group(2)))] += 1
    return out


def list_items(page: str) -> Counter:
    return Counter(plain(m.group(1)) for line in page.splitlines() if (m := _LIST.match(line)))


def table_cells(page: str) -> tuple[int, Counter]:
    tables, cells, inside = 0, Counter(), False
    for line in page.splitlines():
        row = line.strip()
        if row.startswith("|") and row.endswith("|"):
            if not inside:
                tables += 1
            inside = True
            if not re.fullmatch(r"\|[\s:|-]*\|", row):
                cells.update(plain(c) for c in row[1:-1].split("|"))
        else:
            inside = False
    return tables, cells


def char_similarity(ref: str, ours: str) -> float:
    a, b = normalise(ref), normalise(ours)
    if not a and not b:
        return 1.0
    return Levenshtein.normalized_similarity(a, b)


def reading_order(ref: str, ours: str) -> float:
    a, b = plain(ref).split(), plain(ours).split()
    if not a and not b:
        return 1.0
    return LCSseq.normalized_similarity(a, b)


def score(ref_pages: list[str], our_pages: list[str]) -> dict:
    if len(ref_pages) != len(our_pages):
        raise ValueError(f"page counts differ: reference {len(ref_pages)}, ours {len(our_pages)}")
    weights = [max(len(p), 1) for p in ref_pages]
    total = sum(weights)
    chars = sum(w * char_similarity(r, o) for w, r, o in zip(weights, ref_pages, our_pages)) / total
    order = sum(w * reading_order(r, o) for w, r, o in zip(weights, ref_pages, our_pages)) / total
    h = prf(sum((headings(p) for p in ref_pages), Counter()), sum((headings(p) for p in our_pages), Counter()))
    li = prf(sum((list_items(p) for p in ref_pages), Counter()), sum((list_items(p) for p in our_pages), Counter()))
    rt = [table_cells(p) for p in ref_pages]
    ot = [table_cells(p) for p in our_pages]
    cells = prf(sum((c for _, c in rt), Counter()), sum((c for _, c in ot), Counter()))
    return {
        "char_similarity": round(chars, 4),
        "reading_order": round(order, 4),
        "headings_p": round(h.precision, 4), "headings_r": round(h.recall, 4),
        "lists_p": round(li.precision, 4), "lists_r": round(li.recall, 4),
        "tables_ref": sum(n for n, _ in rt), "tables_ours": sum(n for n, _ in ot),
        "tables_matched": sum(min(r, o) for (r, _), (o, _) in zip(rt, ot)),
        "table_cells_f1": round(cells.f1, 4),
    }
