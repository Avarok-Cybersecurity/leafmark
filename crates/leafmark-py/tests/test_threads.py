"""threads: identical output for every value; the GIL is released during extraction."""

from __future__ import annotations

import os
import sys
import threading
import time

import pytest

import leafmark


def test_default_threads_is_all_cores() -> None:
    import os

    expected = len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else os.cpu_count()
    assert leafmark.default_threads() == expected


@pytest.mark.parametrize("kwargs", [{}, {"page_chunks": True}, {"extract_words": True}, {"pages": [3, 0, 3]}])
def test_threads_one_and_all_give_identical_output(long_path: str, kwargs: dict) -> None:
    single = leafmark.to_markdown(long_path, threads=1, **kwargs)
    assert leafmark.to_markdown(long_path, threads=None, **kwargs) == single
    assert leafmark.to_markdown(long_path, threads=3, **kwargs) == single
    assert leafmark.to_markdown(long_path, **kwargs) == single


def test_threads_argument_errors(long_path: str) -> None:
    for bad in (0, -2):
        with pytest.raises(ValueError, match="threads must be None or at least 1"):
            leafmark.to_markdown(long_path, threads=bad)
    with pytest.raises(TypeError):
        leafmark.to_markdown(long_path, threads="many")


# Rationale: enough repetitions that the calls outlast the main thread's 5 ms nap many times over.
REPEATS = 40


def _ran_beside(call: "object") -> tuple:
    """Runs `call` REPEATS times in a thread and reports whether this thread got the GIL back
    while those calls were still running. With a 30 s switch interval nothing is preempted, so
    the only way back in is a call that releases the GIL: a call that holds it lets this thread
    run again only when every repetition is done. A yes/no answer, not a timing ratio."""
    old = sys.getswitchinterval()
    sys.setswitchinterval(30.0)
    try:
        started, done = threading.Event(), threading.Event()
        result: list = []

        def work() -> None:
            started.set()
            for _ in range(REPEATS):
                out = call()  # type: ignore[operator]
            result.append(out)
            done.set()

        t = threading.Thread(target=work)
        t.start()
        started.wait()
        time.sleep(0.005)
        overlapped = not done.is_set()
        t.join()
    finally:
        sys.setswitchinterval(old)
    return overlapped, result[0]


def test_the_probe_sees_a_call_that_holds_the_gil() -> None:
    big = list(range(2_000_000, 0, -1))
    overlapped, _ = _ran_beside(lambda: sorted(big))
    assert not overlapped


@pytest.mark.parametrize("threads", [1, None])
def test_gil_is_released_during_to_markdown(long_path: str, threads: object) -> None:
    with leafmark.open(long_path) as d:
        overlapped, md = _ran_beside(lambda: leafmark.to_markdown(d, threads=threads))
    assert "Section 119" in md
    assert overlapped


@pytest.mark.parametrize("option", ["text", "dict"])
def test_gil_is_released_during_get_text_pages(long_path: str, option: str) -> None:
    with leafmark.open(long_path) as d:
        overlapped, pages = _ran_beside(lambda: d.get_text_pages(option, threads=1))
    assert len(pages) == 120
    assert overlapped


def test_concurrent_calls_from_python_threads(long_path: str) -> None:
    expected = leafmark.to_markdown(long_path, threads=1)
    results: list = []
    threads = [
        threading.Thread(target=lambda n=n: results.append(leafmark.to_markdown(long_path, threads=n)))
        for n in (1, 2, None, 2)
    ]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert results == [expected] * 4
