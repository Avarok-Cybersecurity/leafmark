"""pytest plugin: records, per test, only its node id, outcome and the exception class name.

Loaded with ``-p leafmark_record``; writes JSON to the path in ``LEAFMARK_RECORD_OUT``. It never
records or prints an exception message, a traceback or any source: the upstream suite is AGPL and
leafmark is a clean-room implementation, so only the class name of a failure leaves the run.
"""

from __future__ import annotations

import json
import os
import re
from typing import Optional

import pytest

_OUT_ENV = "LEAFMARK_RECORD_OUT"
_IDENT = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")
_SEVERITY = {"passed": 0, "skipped": 1, "xfailed": 1, "xpassed": 1, "failed": 2, "error": 3}

_outcomes: dict[str, str] = {}
_exc_types: dict[str, str] = {}


def _class_name(exc: BaseException) -> str:
    """The innermost meaningful class name: pytest wraps import failures in CollectError."""
    seen: set[int] = set()
    while type(exc).__name__ == "CollectError" and id(exc) not in seen:
        seen.add(id(exc))
        inner = exc.__cause__ or exc.__context__
        if inner is None:
            break
        exc = inner
    name = type(exc).__name__
    if not _IDENT.match(name):
        raise RuntimeError("exception class name is not an identifier")
    return name


def _merge(nodeid: str, outcome: str) -> None:
    previous = _outcomes.get(nodeid)
    if previous is None or _SEVERITY[outcome] > _SEVERITY[previous]:
        _outcomes[nodeid] = outcome


def pytest_exception_interact(
    node: pytest.Item | pytest.Collector,
    call: pytest.CallInfo[object],
    report: pytest.CollectReport | pytest.TestReport,
) -> None:
    if call.excinfo is not None and report.nodeid not in _exc_types:
        _exc_types[report.nodeid] = _class_name(call.excinfo.value)


def pytest_collectreport(report: pytest.CollectReport) -> None:
    if report.failed:
        _merge(report.nodeid, "error")


def pytest_runtest_logreport(report: pytest.TestReport) -> None:
    wasxfail: Optional[str] = getattr(report, "wasxfail", None)
    if wasxfail is not None:
        _merge(report.nodeid, "xfailed" if report.skipped else "xpassed")
    elif report.when == "call":
        _merge(report.nodeid, report.outcome)
    elif report.failed:
        _merge(report.nodeid, "error")
    elif report.skipped:
        _merge(report.nodeid, "skipped")


def pytest_sessionfinish(session: pytest.Session, exitstatus: int) -> None:
    path = os.environ.get(_OUT_ENV)
    if not path:
        raise RuntimeError(f"{_OUT_ENV} is not set")
    records = []
    for nodeid, outcome in sorted(_outcomes.items()):
        record = {"nodeid": nodeid, "outcome": outcome}
        if outcome in ("failed", "error"):
            record["exception"] = _exc_types.get(nodeid, "Unknown")
        records.append(record)
    with open(path, "w", encoding="utf-8") as fh:
        json.dump({"exitstatus": int(exitstatus), "tests": records}, fh, indent=1)
