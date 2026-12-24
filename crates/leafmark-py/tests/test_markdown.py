"""leafmark.to_markdown: signature, defaults, return shapes, options and errors (spec 01)."""

from __future__ import annotations

import inspect
import pathlib
import re

import pytest

import leafmark

SPEC = pathlib.Path(__file__).resolve().parents[3] / "docs" / "spec" / "01-pymupdf4llm-api.md"
CHUNK_KEYS = ["metadata", "toc_items", "tables", "images", "graphics", "text", "words"]
META_KEYS = [
    "format", "title", "author", "subject", "keywords", "creator", "producer",
    "creationDate", "modDate", "trapped", "encryption", "file_path", "page_count", "page",
]


def spec_signature() -> str:
    text = SPEC.read_text(encoding="utf-8")
    block = re.search(r"```\nto_markdown(\(doc.*?\)) -> str\n```", text, re.S)
    assert block, "classic signature block not found in spec 01"
    return " ".join(block.group(1).split())


def test_signature_is_the_classic_one_plus_threads() -> None:
    expected = spec_signature().replace(", **kwargs)", ", threads=None, **kwargs)")
    assert str(inspect.signature(leafmark.to_markdown)) == expected


def test_signature_defaults_come_from_the_core_table() -> None:
    params = inspect.signature(leafmark.to_markdown).parameters
    defaults = leafmark._leafmark._markdown_defaults()
    assert list(defaults) == [p for p in params if p not in ("doc", "kwargs")]
    for name, value in defaults.items():
        assert params[name].default == value
        assert params[name].kind is inspect.Parameter.KEYWORD_ONLY


def test_extra_positional_arguments_are_refused(sample_path: str) -> None:
    with pytest.raises(TypeError):
        leafmark.to_markdown(sample_path, [0])  # type: ignore[misc]


def test_returns_markdown_text(sample_path: str) -> None:
    md = leafmark.to_markdown(sample_path)
    assert isinstance(md, str)
    assert "Title Here" in md and "Plain body on page two." in md
    assert "|A|B|C|" in md


def test_page_chunks_shape(sample_path: str) -> None:
    chunks = leafmark.to_markdown(sample_path, page_chunks=True)
    assert isinstance(chunks, list) and len(chunks) == 3
    first = chunks[0]
    assert list(first) == CHUNK_KEYS
    assert list(first["metadata"]) == META_KEYS
    assert first["metadata"]["file_path"] == sample_path
    assert first["metadata"]["page_count"] == 3
    assert [c["metadata"]["page"] for c in chunks] == [1, 2, 3]
    assert first["toc_items"] == [[1, "Title Here", 1]]
    assert chunks[1]["toc_items"] == [[2, "Second", 2]]
    table = first["tables"][0]
    assert list(table) == ["bbox", "rows", "columns"]
    assert isinstance(table["bbox"], tuple) and len(table["bbox"]) == 4
    assert (table["rows"], table["columns"]) == (3, 3)
    image = first["images"][0]
    assert list(image) == [
        "number", "bbox", "transform", "width", "height", "colorspace", "cs-name",
        "xres", "yres", "bpc", "size", "has-mask",
    ]
    assert isinstance(image["bbox"], leafmark.Rect) and len(image["transform"]) == 6
    assert (image["width"], image["height"], image["cs-name"]) == (2, 2, "DeviceRGB")
    assert all(isinstance(g, leafmark.Rect) for c in chunks for g in c["graphics"])
    assert isinstance(first["text"], str) and first["words"] == []


def test_chunks_text_joins_to_the_string_output(sample_path: str) -> None:
    chunks = leafmark.to_markdown(sample_path, page_chunks=True)
    assert "".join(c["text"] for c in chunks) == leafmark.to_markdown(sample_path)


def test_extract_words_forces_chunks_with_word_tuples(sample_path: str) -> None:
    chunks = leafmark.to_markdown(sample_path, extract_words=True)
    assert isinstance(chunks, list)
    words = chunks[0]["words"]
    assert words and all(len(w) == 8 for w in words)
    x0, y0, x1, y1, word, block, line, wno = words[0]
    assert all(isinstance(v, float) for v in (x0, y0, x1, y1))
    assert word == "Title" and all(isinstance(v, int) for v in (block, line, wno))


def test_pages_keep_order_duplicates_and_negatives(sample_path: str) -> None:
    chunks = leafmark.to_markdown(sample_path, pages=[1, 0, 0, -1], page_chunks=True)
    assert [c["metadata"]["page"] for c in chunks] == [2, 1, 1, 3]
    assert leafmark.to_markdown(sample_path, pages=range(1)) == leafmark.to_markdown(sample_path, pages=[0])


def test_pages_errors(sample_path: str) -> None:
    with pytest.raises(IndexError, match=r"^page 5 not in document$"):
        leafmark.to_markdown(sample_path, pages=[5])
    with pytest.raises(TypeError, match="'int' object is not iterable"):
        leafmark.to_markdown(sample_path, pages=0)


def test_page_separators(sample_path: str) -> None:
    md = leafmark.to_markdown(sample_path, pages=[1], page_separators=True)
    assert md.endswith("\n\n--- end of page=1 ---\n\n")


def test_table_options(sample_path: str) -> None:
    html = leafmark.to_markdown(sample_path, pages=[0], table_output="html")
    assert "<table>" in html
    plain = leafmark.to_markdown(sample_path, pages=[0], table_strategy=None)
    assert "|A|B|C|" not in plain
    with pytest.raises(ValueError, match=r"^'table_output' must be 'markdown' or 'html'\.$"):
        leafmark.to_markdown(sample_path, table_output="latex")
    with pytest.raises(ValueError, match="table_strategy"):
        leafmark.to_markdown(sample_path, table_strategy="text")


def test_margins_forms_and_errors(sample_path: str) -> None:
    for m in (0, 10.5, (0, 0), [0, 0, 0, 0]):
        assert isinstance(leafmark.to_markdown(sample_path, margins=m), str)
    with pytest.raises(ValueError, match=r"^margins must be one, two or four floats$"):
        leafmark.to_markdown(sample_path, margins=(1, 2, 3))


@pytest.mark.parametrize("key", ["write_images", "embed_images"])
def test_image_output_is_phase_two(sample_path: str, key: str) -> None:
    with pytest.raises(NotImplementedError, match="phase 2"):
        leafmark.to_markdown(sample_path, **{key: True})


def test_unknown_and_layout_only_keywords_are_ignored(sample_path: str) -> None:
    base = leafmark.to_markdown(sample_path)
    assert leafmark.to_markdown(sample_path, bogus_kw=1, header=False, use_ocr=True, page_width=100) == base


def test_option_value_errors(sample_path: str) -> None:
    with pytest.raises(ValueError):
        leafmark.to_markdown(sample_path, image_size_limit=1.5)
    with pytest.raises(TypeError):
        leafmark.to_markdown(sample_path, dpi="high")


def test_inputs(sample_path: str) -> None:
    expected = leafmark.to_markdown(sample_path)
    assert leafmark.to_markdown(pathlib.Path(sample_path)) == expected
    with leafmark.open(sample_path) as d:
        assert leafmark.to_markdown(d) == expected

    class Foreign:
        name = "foreign.pdf"

        def tobytes(self) -> bytes:
            return pathlib.Path(sample_path).read_bytes()

    assert leafmark.to_markdown(Foreign()) == expected
    meta = leafmark.to_markdown(Foreign(), page_chunks=True)[0]["metadata"]
    assert meta["file_path"] == "foreign.pdf"


def test_input_errors(tmp_path: pathlib.Path, sample_path: str) -> None:
    with pytest.raises(TypeError, match=r"^bad filename: type\(filename\)=<class 'bytes'> filename=b'%PDF"):
        leafmark.to_markdown(pathlib.Path(sample_path).read_bytes())
    with pytest.raises(TypeError, match=r"^bad filename: type\(filename\)=<class 'int'> filename=12\.$"):
        leafmark.to_markdown(12)
    with pytest.raises(leafmark.FileNotFoundError, match=r"^no such file: 'missing\.pdf'$"):
        leafmark.to_markdown("missing.pdf")
    epub = tmp_path / "book.epub"
    epub.write_bytes(b"PK\x03\x04 not a pdf")
    with pytest.raises(leafmark.FileDataError, match=r"as type epub\.$"):
        leafmark.to_markdown(str(epub))


def test_locked_document_is_refused(locked_bytes: bytes) -> None:
    d = leafmark.open(stream=locked_bytes)
    with pytest.raises(ValueError, match=r"^document closed or encrypted$"):
        leafmark.to_markdown(d)
    assert d.authenticate("user") == 2
    assert "Secret text" in leafmark.to_markdown(d)
