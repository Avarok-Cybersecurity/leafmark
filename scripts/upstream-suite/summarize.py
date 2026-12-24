"""Classify the recorded upstream-suite results and compare them with known-differences.json.

Pure functions over the plugin's records (no I/O); run.py does the reading and writing.
"""

from __future__ import annotations

from typing import TypedDict

# A failure of one of these classes means the test used a name leafmark does not provide
# (docs/COMPAT.md lists those as "not provided"): out of scope, not a behavioural difference.
OUT_OF_SCOPE = frozenset(
    {"AttributeError", "NotImplementedError", "ImportError", "ModuleNotFoundError"}
)
FAILING = frozenset({"failed", "error"})


class Record(TypedDict, total=False):
    nodeid: str
    outcome: str
    exception: str


class Summary(TypedDict):
    total: int
    passed: int
    skipped_by_suite: int
    xfailed: int
    xpassed: int
    failed: int
    out_of_scope: int
    in_scope_failing: int
    out_of_scope_by_exception: dict[str, list[str]]
    in_scope_by_exception: dict[str, list[str]]


def _group(records: list[Record]) -> dict[str, list[str]]:
    groups: dict[str, list[str]] = {}
    for record in records:
        groups.setdefault(record["exception"], []).append(record["nodeid"])
    return {name: sorted(ids) for name, ids in sorted(groups.items())}


def summarize(records: list[Record]) -> Summary:
    def count(outcome: str) -> int:
        return sum(1 for r in records if r["outcome"] == outcome)

    failing = [r for r in records if r["outcome"] in FAILING]
    out = [r for r in failing if r["exception"] in OUT_OF_SCOPE]
    inside = [r for r in failing if r["exception"] not in OUT_OF_SCOPE]
    return {
        "total": len(records),
        "passed": count("passed"),
        "skipped_by_suite": count("skipped"),
        "xfailed": count("xfailed"),
        "xpassed": count("xpassed"),
        "failed": len(failing),
        "out_of_scope": len(out),
        "in_scope_failing": len(inside),
        "out_of_scope_by_exception": _group(out),
        "in_scope_by_exception": _group(inside),
    }


def in_scope_failures(summary: Summary) -> dict[str, str]:
    return {
        nodeid: exception
        for exception, ids in summary["in_scope_by_exception"].items()
        for nodeid in ids
    }


def compare(actual: dict[str, str], known: dict[str, str]) -> list[str]:
    """Problems that fail the job: new in-scope failures, and listed ones that changed.

    A listed test that passes, is skipped, fails out of scope or fails with another class must be
    taken off (or corrected in) the list, so the list only ever shrinks or is corrected.
    """
    problems: list[str] = []
    for nodeid, exception in sorted(actual.items()):
        listed = known.get(nodeid)
        if listed is None:
            problems.append(f"new in-scope failure ({exception}): {nodeid}")
        elif listed != exception:
            problems.append(f"listed as {listed}, now fails with {exception}: {nodeid}")
    for nodeid in sorted(set(known) - set(actual)):
        problems.append(f"listed but no longer an in-scope failure (remove it): {nodeid}")
    return problems
