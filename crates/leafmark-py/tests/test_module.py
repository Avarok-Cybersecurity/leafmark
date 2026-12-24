"""Module-level surface: engine switch, layout-only functions, versions, import aliases."""

from __future__ import annotations

import importlib
import pathlib

import pytest

import leafmark


def test_use_layout() -> None:
    assert leafmark.use_layout(False) is None
    with pytest.raises(NotImplementedError, match="classic engine"):
        leafmark.use_layout(True)


@pytest.mark.parametrize("name", ["to_text", "to_json", "to_chunks"])
def test_layout_only_functions(sample_path: str, name: str) -> None:
    with pytest.raises(NotImplementedError) as info:
        getattr(leafmark, name)(sample_path, page_chunks=True)
    assert str(info.value) == f"Function '{name}' is only available in PyMuPDF-Layout mode"


def test_versions() -> None:
    assert leafmark.version == leafmark.VERSION == leafmark.__version__
    assert leafmark.version_tuple == tuple(int(p) for p in leafmark.__version__.split("."))


def test_aliases_cover_the_supported_surface(sample_path: str) -> None:
    pymupdf4llm = importlib.import_module("leafmark")
    pymupdf = importlib.import_module("leafmark")
    for name in ("to_markdown", "IdentifyHeaders", "TocHeaders", "use_layout", "to_text", "version"):
        assert hasattr(pymupdf4llm, name)
    for name in ("open", "Document", "Page", "Rect", "Point", "FileDataError", "EmptyFileError",
                 "FileNotFoundError", "TEXT_PRESERVE_IMAGES", "TEXTFLAGS_DICT"):
        assert hasattr(pymupdf, name)
    with pymupdf.open(sample_path) as d:
        assert pymupdf4llm.to_markdown(d, pages=[1]).strip().endswith("Plain body on page two.")


def test_typing_files_ship_with_the_wheel() -> None:
    root = pathlib.Path(leafmark.__file__).parent
    assert (root / "py.typed").is_file()
    stub = (root / "__init__.pyi").read_text(encoding="utf-8")
    assert "def to_markdown(" in stub and "Any" not in stub.replace("Any ", "")
    public = [n for n in dir(leafmark) if not n.startswith("_") and n not in ("annotations",)]
    missing = [n for n in public if f" {n}" not in stub and f"{n}:" not in stub and f"class {n}" not in stub]
    assert missing == []
