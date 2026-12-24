"""hdr_info: callables, objects with get_header_id, IdentifyHeaders and TocHeaders (spec 01 §3-4)."""

from __future__ import annotations

import inspect
import sys
import threading

import pytest

import leafmark

SPAN_KEYS = [
    "size", "flags", "bidi", "char_flags", "font", "color", "alpha", "ascender", "descender",
    "text", "origin", "bbox", "line", "block", "dir",
]


def test_callable_receives_a_dict_span_and_the_page(sample_path: str) -> None:
    seen: list = []
    lock = threading.Lock()

    def hook(span: dict, page: object = None) -> str:
        with lock:
            seen.append((list(span), span["text"], page))
        return "## " if span["size"] > 20 else ""

    md = leafmark.to_markdown(sample_path, hdr_info=hook, pages=[0])
    assert md.startswith("## ")
    keys, _, page = next(s for s in seen if s[1] == "Title Here")
    assert keys == SPAN_KEYS
    assert isinstance(page, leafmark.Page) and page.number == 0


def test_span_values_have_get_text_dict_types(sample_path: str) -> None:
    spans: list = []
    leafmark.to_markdown(sample_path, hdr_info=lambda s, page=None: spans.append(s) or "", pages=[0], threads=1)
    s = spans[0]
    assert isinstance(s["size"], float) and isinstance(s["font"], str)
    assert isinstance(s["bbox"], leafmark.Rect) and len(s["origin"]) == 2 and s["dir"] == (1.0, 0.0)
    assert isinstance(s["line"], int) and isinstance(s["block"], int)


def test_object_with_get_header_id(sample_path: str) -> None:
    class Deep:
        def get_header_id(self, span: dict, page: object = None) -> str:
            return "### " if span["size"] > 20 else ""

    assert leafmark.to_markdown(sample_path, hdr_info=Deep(), pages=[0]).startswith("### ")


def test_false_disables_and_true_means_default(sample_path: str) -> None:
    assert not leafmark.to_markdown(sample_path, hdr_info=False).lstrip().startswith("#")
    assert leafmark.to_markdown(sample_path, hdr_info=True) == leafmark.to_markdown(sample_path)


def test_hook_exceptions_propagate(sample_path: str) -> None:
    def boom(span: dict, page: object = None) -> str:
        raise KeyError("boom")

    with pytest.raises(KeyError, match="boom"):
        leafmark.to_markdown(sample_path, hdr_info=boom)
    with pytest.raises(TypeError, match="hdr_info must return a str"):
        leafmark.to_markdown(sample_path, hdr_info=lambda s, page=None: None)
    with pytest.raises(TypeError, match="hdr_info must be"):
        leafmark.to_markdown(sample_path, hdr_info=42)


@pytest.mark.parametrize("threads", [1, 2, None])
def test_hook_works_on_every_executor(sample_path: str, threads: object) -> None:
    md = leafmark.to_markdown(sample_path, hdr_info=lambda s, page=None: "# " if s["size"] > 20 else "", threads=threads)
    assert md.startswith("# **Title Here**") or md.startswith("# Title Here")


def test_identify_headers(sample_path: str) -> None:
    ih = leafmark.IdentifyHeaders(sample_path)
    assert ih.header_id == {24: "# ", 14: "## "}
    assert ih.body_limit == 13
    assert ih.get_header_id({"size": 24.2, "text": "x"}) == "# "
    assert ih.get_header_id({"size": 11.0}) == ""
    assert leafmark.IdentifyHeaders(sample_path, pages=[1]).header_id == {14: "# "}
    assert leafmark.IdentifyHeaders(sample_path, body_limit=30).header_id == {}
    assert leafmark.IdentifyHeaders(sample_path, max_levels=1).header_id == {24: "# "}
    with pytest.raises(ValueError, match="^max_levels must be an integer between 1 and 6$"):
        leafmark.IdentifyHeaders(sample_path, max_levels=7)


@pytest.mark.skipif(sys.version_info < (3, 10), reason="Python 3.9 has no signature for an extension type's constructor")
def test_identify_headers_defaults_match_the_core_table() -> None:
    body_limit, max_levels = leafmark._leafmark._header_defaults()
    sig = inspect.signature(leafmark.IdentifyHeaders)
    assert sig.parameters["body_limit"].default == body_limit == 12
    assert sig.parameters["max_levels"].default == max_levels == 6


def test_identify_headers_as_hdr_info(sample_path: str) -> None:
    ih = leafmark.IdentifyHeaders(sample_path, max_levels=1)
    md = leafmark.to_markdown(sample_path, hdr_info=ih)
    assert md.startswith("# ") and "\n## " not in md


def test_toc_headers(sample_path: str) -> None:
    with leafmark.open(sample_path) as d:
        th = leafmark.TocHeaders(d)
        assert th.TOC == [[1, "Title Here", 1], [2, "Second", 2], [1, "Third", 3]]
        assert th.get_header_id({"text": "Title Here"}, page=d[0]) == "# "
        assert th.get_header_id({"text": "Second"}, page=d[1]) == "## "
        assert th.get_header_id({"text": "Second"}, page=0) == ""
        with pytest.raises(ValueError, match="needs the page"):
            th.get_header_id({"text": "Second"})
        md = leafmark.to_markdown(d, hdr_info=th)
        assert "## " in md and md.startswith("# ")
