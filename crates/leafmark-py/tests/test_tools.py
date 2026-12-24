"""`TOOLS`, the process-wide settings object (docs/spec/08-tools.md)."""

from __future__ import annotations

import subprocess
import sys

import pytest

import leafmark


def fresh(code: str) -> str:
    """Runs `code` in a new interpreter: TOOLS' settings are process-wide, as in PyMuPDF."""
    run = subprocess.run([sys.executable, "-c", "import leafmark; T = leafmark.TOOLS\n" + code],
                         capture_output=True, text=True, check=True)
    return run.stdout.strip()


def test_tools_is_a_class_with_static_methods() -> None:
    assert isinstance(leafmark.TOOLS, type)
    assert leafmark.TOOLS.mupdf_warnings() == ""


def test_warnings_store_starts_empty_and_reset_returns_none() -> None:
    assert leafmark.TOOLS.mupdf_warnings(reset=0) == ""
    assert leafmark.TOOLS.reset_mupdf_warnings() is None


def test_clean_document_leaves_no_messages(sample_path: str) -> None:
    with leafmark.open(sample_path) as doc:
        for page in doc:
            page.get_text("dict")
    assert leafmark.TOOLS.mupdf_warnings() == ""


def test_display_switches_report_int_defaults_then_bools() -> None:
    out = fresh("print(repr(T.mupdf_display_errors()), repr(T.mupdf_display_warnings()),"
                " repr(T.mupdf_display_errors(False)), repr(T.mupdf_display_errors()),"
                " repr(T.mupdf_display_warnings(True)))")
    assert out == "1 0 False False True"


def test_geometry_switches_query_false_and_refuse_on() -> None:
    for switch in (leafmark.TOOLS.set_small_glyph_heights, leafmark.TOOLS.set_subset_fontnames,
                   leafmark.TOOLS.unset_quad_corrections):
        assert switch() is False
        assert switch(False) is False
        with pytest.raises(NotImplementedError, match="leafmark"):
            switch(True)


def test_gen_id_counts_from_one() -> None:
    assert fresh("print([T.gen_id() for _ in range(3)])") == "[1, 2, 3]"
