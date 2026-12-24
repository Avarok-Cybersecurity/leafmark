"""Differential shapes against the reference packages (run black-box, only when importable):
types, dict keys and their order, tuple lengths, exception classes and messages. Content
fidelity is measured by the benchmark, not here."""

from __future__ import annotations

import inspect
import pathlib
from typing import Callable

import pytest

import leafmark

pymupdf = pytest.importorskip("pymupdf")
pymupdf4llm = pytest.importorskip("pymupdf4llm")


@pytest.fixture(scope="module", autouse=True)
def classic_engine() -> None:
    pymupdf4llm.use_layout(False)


def shape_diff(ours: object, ref: object, path: str = "$") -> list:
    """Paths where the two values differ in shape (not in content)."""
    if type(ref).__name__ in ("Rect", "Point"):
        return [] if type(ours).__name__ == type(ref).__name__ else [f"{path}: {type(ours).__name__} vs {type(ref).__name__}"]
    if isinstance(ref, dict):
        if not isinstance(ours, dict):
            return [f"{path}: {type(ours).__name__} vs dict"]
        if list(ours) != list(ref):
            return [f"{path}: keys {list(ours)} vs {list(ref)}"]
        return [d for k in ref for d in shape_diff(ours[k], ref[k], f"{path}.{k}")]
    if isinstance(ref, tuple):
        if not isinstance(ours, tuple) or len(ours) != len(ref):
            return [f"{path}: {ours!r:.60} vs tuple of {len(ref)}"]
        return [d for i, (a, b) in enumerate(zip(ours, ref)) for d in shape_diff(a, b, f"{path}[{i}]")]
    if isinstance(ref, list):
        if not isinstance(ours, list):
            return [f"{path}: {type(ours).__name__} vs list"]
        if ours and ref:
            return shape_diff(ours[0], ref[0], f"{path}[0]")
        return []
    if ref is None or ours is None:
        return []
    numeric = (int, float)
    if isinstance(ref, numeric) and not isinstance(ref, bool) and isinstance(ours, numeric) and not isinstance(ours, bool):
        return []
    return [] if type(ours) is type(ref) else [f"{path}: {type(ours).__name__} vs {type(ref).__name__}"]


def test_to_markdown_signature_matches() -> None:
    ref = inspect.signature(pymupdf4llm.helpers.pymupdf_rag.to_markdown)
    ours = inspect.signature(leafmark.to_markdown)
    assert [p for p in ours.parameters if p != "threads"] == list(ref.parameters)
    for name, p in ref.parameters.items():
        assert ours.parameters[name].default == p.default, name
        assert ours.parameters[name].kind == p.kind, name


@pytest.mark.parametrize(
    "kwargs", [{}, {"page_chunks": True}, {"extract_words": True}, {"pages": [2, 0], "page_chunks": True}]
)
def test_to_markdown_shapes(sample_path: str, kwargs: dict) -> None:
    ours = leafmark.to_markdown(sample_path, **kwargs)
    ref = pymupdf4llm.to_markdown(sample_path, **kwargs)
    assert shape_diff(ours, ref) == []
    if isinstance(ref, list):
        assert len(ours) == len(ref)
        assert [c["metadata"]["page"] for c in ours] == [c["metadata"]["page"] for c in ref]


@pytest.mark.parametrize("option", ["text", "blocks", "words", "dict", "rawdict", "json"])
@pytest.mark.parametrize("page", [0, 1, 2])
def test_get_text_shapes(sample_path: str, option: str, page: int) -> None:
    with leafmark.open(sample_path) as a, pymupdf.open(sample_path) as b:
        ours, ref = a[page].get_text(option), b[page].get_text(option)
    if option == "json":
        import json

        ours, ref = json.loads(ours), json.loads(ref)
    assert shape_diff(ours, ref) == []


def test_document_shapes(sample_path: str) -> None:
    with leafmark.open(sample_path) as a, pymupdf.open(sample_path) as b:
        assert shape_diff(a.metadata, b.metadata) == [] and a.metadata == b.metadata
        assert a.get_toc() == b.get_toc()
        assert shape_diff(a.get_toc(False)[1][3], {k: v for k, v in b.get_toc(False)[1][3].items()}) == []
        for name in ("page_count", "is_pdf", "is_encrypted", "needs_pass", "name"):
            assert getattr(a, name) == getattr(b, name), name
        for i in range(3):
            for name in ("number", "rotation", "rect", "mediabox", "cropbox"):
                assert getattr(a[i], name) == getattr(b[i], name), (i, name)
                assert repr(getattr(a[i], name)) == repr(getattr(b[i], name)), (i, name)


def test_locked_document_matches(locked_bytes: bytes) -> None:
    a, b = leafmark.open(stream=locked_bytes), pymupdf.open(stream=locked_bytes)
    assert (a.is_encrypted, a.needs_pass, a.metadata) == (b.is_encrypted, b.needs_pass, b.metadata)
    assert [x.authenticate(p) for x in (a, b) for p in ("bad",)] == [0, 0]
    assert a.authenticate("owner") == b.authenticate("owner")
    assert a.metadata == b.metadata


def _error(call: Callable[[], object]) -> tuple:
    try:
        call()
    except BaseException as e:  # noqa: BLE001 (comparing whatever the target raises)
        return type(e).__name__, str(e), [c.__name__ for c in type(e).__mro__]
    return ("no error",)


def test_error_classes_and_messages(chdir_tmp: pathlib.Path, sample_path: str, locked_bytes: bytes) -> None:
    (chdir_tmp / "empty.pdf").write_bytes(b"")
    (chdir_tmp / "np.pdf").write_bytes(b"hello")
    cases: list = [
        lambda m: m.open("missing.pdf"),
        lambda m: m.open("."),
        lambda m: m.open("empty.pdf"),
        lambda m: m.open(stream=b""),
        lambda m: m.open(stream=b"hello world"),
        lambda m: m.open("np.pdf"),
        lambda m: m.open(sample_path)[3],
        lambda m: m.open(sample_path).load_page(99),
        lambda m: m.open(sample_path)["x"],
        lambda m: m.open(sample_path)[0].get_text("bogus"),
        lambda m: m.open(stream=locked_bytes).get_toc(),
        lambda m: m.open(stream=locked_bytes).load_page(0),
    ]
    for case in cases:
        assert _error(lambda: case(leafmark)) == _error(lambda: case(pymupdf))
    m4 = [
        lambda m: m.to_markdown(sample_path, pages=[7]),
        lambda m: m.to_markdown(sample_path, table_output="latex"),
        lambda m: m.to_markdown(sample_path, margins=(1, 2, 3)),
        lambda m: m.to_markdown(12),
        lambda m: m.to_markdown("missing.pdf"),
        lambda m: m.to_markdown(m.open(stream=locked_bytes) if m is leafmark else pymupdf.open(stream=locked_bytes)),
        lambda m: m.to_text(sample_path),
        lambda m: m.IdentifyHeaders(sample_path, max_levels=7),
    ]
    for case in m4:
        assert _error(lambda: case(leafmark)) == _error(lambda: case(pymupdf4llm))


def test_header_classes_match(sample_path: str) -> None:
    for kwargs in ({}, {"pages": [1]}, {"body_limit": 30}, {"max_levels": 1}):
        ours = leafmark.IdentifyHeaders(sample_path, **kwargs)
        ref = pymupdf4llm.IdentifyHeaders(sample_path, **kwargs)
        assert (ours.header_id, ours.body_limit) == (ref.header_id, ref.body_limit), kwargs
    with leafmark.open(sample_path) as a, pymupdf.open(sample_path) as b:
        assert leafmark.TocHeaders(a).TOC == pymupdf4llm.TocHeaders(b).TOC
        span = {"text": "Second", "size": 14.0}
        assert leafmark.TocHeaders(a).get_header_id(span, page=a[1]) == pymupdf4llm.TocHeaders(b).get_header_id(span, page=b[1])


def test_hdr_info_span_matches(sample_path: str) -> None:
    seen: dict = {}

    def hook(name: str) -> Callable[..., str]:
        def f(span: dict, page: object = None) -> str:
            seen.setdefault(name, (span, page))
            return ""
        return f

    leafmark.to_markdown(sample_path, hdr_info=hook("ours"), pages=[0], threads=1)
    pymupdf4llm.to_markdown(sample_path, hdr_info=hook("ref"), pages=[0])
    assert shape_diff(seen["ours"][0], seen["ref"][0]) == []
    assert seen["ours"][1].number == seen["ref"][1].number == 0
