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


def _spin(until: threading.Event) -> int:
    count = 0
    while not until.is_set():
        count += 1
    return count


# Rationale: long enough that thread start-up is under 5% of the measured window.
MEASURE_S = 0.4


def _free_rate() -> float:
    """Iterations per second of the spin loop when nothing else wants the GIL."""
    stop = threading.Event()
    timer = threading.Timer(0.05, stop.set)
    start = time.perf_counter()
    timer.start()
    count = _spin(stop)
    return count / (time.perf_counter() - start)


def _share_of_time_this_thread_ran(call: "object") -> tuple:
    """Runs `call` in a thread; the fraction of the free spin rate this thread kept meanwhile.
    Near 1 when the call runs without the GIL, near 0 when it holds it."""
    old = sys.getswitchinterval()
    sys.setswitchinterval(0.0002)
    try:
        rate = _free_rate()
        done = threading.Event()
        result: list = []

        def work() -> None:
            # Repeat the call for at least MEASURE_S: one 20 ms call left thread start-up and the
            # result's conversion as a large, noisy part of the window on CI runners.
            until = time.perf_counter() + MEASURE_S
            result.append(call())  # type: ignore[operator]
            while time.perf_counter() < until:
                call()  # type: ignore[operator]
            done.set()

        t = threading.Thread(target=work)
        start = time.perf_counter()
        t.start()
        count = _spin(done)
        elapsed = time.perf_counter() - start
        t.join()
    finally:
        sys.setswitchinterval(old)
    return count / (rate * elapsed), elapsed, result[0]


# The parallel case leaves one core free for the measuring thread: with every core busy (None on
# a 4-core runner) the share falls because of CPU contention, not the GIL.
@pytest.mark.parametrize("threads", [1, max(2, (os.cpu_count() or 3) - 1)])
def test_gil_is_released_during_to_markdown(long_path: str, threads: object) -> None:
    with leafmark.open(long_path) as d:
        share, elapsed, md = _share_of_time_this_thread_ran(lambda: leafmark.to_markdown(d, threads=threads))
    assert "Section 119" in md
    assert share > 0.3, (share, elapsed)


def test_gil_is_released_during_get_text_pages(long_path: str) -> None:
    # "text": one str per page to build, so the share measures extraction, not dict building
    # (which needs the GIL by nature and left the share near the bar on CI runners).
    with leafmark.open(long_path) as d:
        share, elapsed, pages = _share_of_time_this_thread_ran(lambda: d.get_text_pages("text", threads=1))
    assert len(pages) == 120
    assert share > 0.3, (share, elapsed)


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
