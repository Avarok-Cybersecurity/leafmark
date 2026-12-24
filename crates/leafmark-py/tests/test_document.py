"""leafmark.open / Document: the PyMuPDF document surface (spec 03 §1-4)."""

from __future__ import annotations

import builtins
import io
import os
import pathlib

import pytest

import leafmark

META_KEYS = [
    "format", "title", "author", "subject", "keywords", "creator", "producer",
    "creationDate", "modDate", "trapped", "encryption",
]


def test_exception_hierarchy() -> None:
    assert leafmark.FileNotFoundError.__mro__[1] is RuntimeError
    assert not issubclass(leafmark.FileNotFoundError, builtins.FileNotFoundError)
    assert leafmark.FileDataError.__mro__[1] is RuntimeError
    assert leafmark.EmptyFileError.__mro__[1:3] == (leafmark.FileDataError, RuntimeError)


def test_open_forms(sample_path: str) -> None:
    data = pathlib.Path(sample_path).read_bytes()
    for d in (
        leafmark.open(sample_path),
        leafmark.open(pathlib.Path(sample_path)),
        leafmark.open(stream=data),
        leafmark.open(stream=bytearray(data)),
        leafmark.open(stream=memoryview(data)),
        leafmark.open(stream=io.BytesIO(data)),
        leafmark.open("pdf", data),
        leafmark.open(stream=data, filetype="pdf"),
        leafmark.Document(sample_path),
    ):
        assert d.page_count == 3
    assert leafmark.open(sample_path).name == sample_path
    assert leafmark.open(stream=data).name is None


def test_open_empty_document() -> None:
    d = leafmark.open()
    assert d.page_count == 0 and len(d) == 0
    assert d.metadata == dict.fromkeys(META_KEYS, "") | {"format": "PDF 1.7", "encryption": None}


def test_open_errors(chdir_tmp: pathlib.Path) -> None:
    (chdir_tmp / "empty.pdf").write_bytes(b"")
    (chdir_tmp / "np.pdf").write_bytes(b"hello")
    (chdir_tmp / "np.bin").write_bytes(b"\x00\x01garbage")
    cases = [
        (lambda: leafmark.open("does_not_exist.pdf"), leafmark.FileNotFoundError, "no such file: 'does_not_exist.pdf'"),
        (lambda: leafmark.open("."), leafmark.FileDataError, "'.' is no file"),
        (lambda: leafmark.open("empty.pdf"), leafmark.EmptyFileError, "Cannot open empty file: filename='empty.pdf'."),
        (lambda: leafmark.open(stream=b""), leafmark.EmptyFileError, "Cannot open empty stream."),
        (lambda: leafmark.open(stream=b"hello world"), leafmark.FileDataError, "Failed to open stream"),
        (lambda: leafmark.open("np.pdf"), leafmark.FileDataError, "Failed to open file 'np.pdf' as type pdf."),
        (lambda: leafmark.open("np.bin"), leafmark.FileDataError, "Failed to open file 'np.bin' as type bin."),
    ]
    for call, exc, message in cases:
        with pytest.raises(exc) as info:
            call()
        assert str(info.value) == message
    with pytest.raises(leafmark.FileDataError, match="PDF documents only"):
        leafmark.open(stream=b"%PDF-1.7", filetype="epub")
    with pytest.raises(TypeError, match="bad filename"):
        leafmark.open(b"%PDF-1.7")  # type: ignore[arg-type]


def test_pages_access(doc: leafmark.Document) -> None:
    assert len(doc) == doc.page_count == 3
    assert [p.number for p in doc] == [0, 1, 2]
    assert doc[-1].number == 2 and doc.load_page(-1).number == 2
    assert doc.load_page().number == 0
    with pytest.raises(IndexError, match=r"^page 3 not in document$"):
        doc[3]
    with pytest.raises(IndexError, match=r"^page -4 not in document$"):
        doc[-4]
    with pytest.raises(ValueError, match=r"^page not in document$"):
        doc.load_page(10**6)
    with pytest.raises(AssertionError, match=r"^Invalid item number: i='x'\.$"):
        doc["x"]  # type: ignore[index]


def test_metadata(doc: leafmark.Document) -> None:
    m = doc.metadata
    assert m is not None and list(m) == META_KEYS
    assert m["format"] == "PDF 1.7" and m["title"] == "Generated" and m["author"] == "Tests"
    assert m["keywords"] == "a, b\r\n"
    assert m["creationDate"] == "D:20240102030405+05'30'"
    assert m["encryption"] is None and m["producer"] == ""


def test_toc(doc: leafmark.Document) -> None:
    assert doc.get_toc() == [[1, "Title Here", 1], [2, "Second", 2], [1, "Third", 3]]
    full = doc.get_toc(simple=False)
    lvl, title, page, dest = full[0]
    assert (lvl, title, page) == (1, "Title Here", 1)
    assert list(dest)[:5] == ["kind", "xref", "page", "to", "zoom"]
    assert dest["kind"] == 1 and dest["page"] == 0 and isinstance(dest["xref"], int)
    assert isinstance(dest["to"], leafmark.Point) and dest["to"] == (0.0, 0.0)
    assert leafmark.open().get_toc() == []


def test_unencrypted_flags(doc: leafmark.Document) -> None:
    assert doc.is_pdf is True
    assert doc.is_encrypted is False and doc.needs_pass == 0
    assert doc.authenticate("anything") == 1


def test_locked_document(locked_bytes: bytes) -> None:
    d = leafmark.open(stream=locked_bytes)
    assert d.is_encrypted is True and d.needs_pass == 1
    assert d.metadata is None and d.page_count == 1
    with pytest.raises(ValueError, match=r"^cannot initialize - document still encrypted$"):
        d.get_toc()
    for call in (lambda: d[0], lambda: d.load_page(0)):
        with pytest.raises(ValueError, match=r"^document closed or encrypted$"):
            call()
    assert d.authenticate("wrong") == 0 and d.is_encrypted
    assert d.authenticate("owner") == 4
    assert d.is_encrypted is False and d.needs_pass == 1
    assert d.metadata is not None and d.metadata["title"] == "Hidden"
    assert d.metadata["encryption"] == "Standard V1 R2 40-bit RC4"
    assert d[0].get_text() == "Secret text\n"
    assert d.get_toc() == [[1, "Secret text", 1]]
    assert leafmark.open(stream=locked_bytes).authenticate("user") == 2


def test_close_and_context_manager(sample_path: str) -> None:
    with leafmark.open(sample_path) as d:
        page = d[0]
        assert d.is_closed is False
    assert d.is_closed is True and d.name == sample_path
    for call in (lambda: d.page_count, lambda: len(d), lambda: d[0], lambda: d.metadata, lambda: d.tobytes()):
        with pytest.raises(ValueError, match=r"^document closed$"):
            call()
    with pytest.raises(AssertionError, match=r"^page is None$"):
        page.get_text()
    d.close()


def test_tobytes_and_repr(sample_path: str) -> None:
    data = pathlib.Path(sample_path).read_bytes()
    with leafmark.open(stream=data) as d:
        assert d.tobytes() == data
        assert leafmark.open(stream=d.tobytes()).page_count == 3

def test_repr_names_the_file_verbatim_and_counts_documents(sample_path: str, tmp_path: pathlib.Path) -> None:
    # A quote, and on POSIX a backslash, which PyMuPDF prints unescaped (on Windows the path has them).
    odd = tmp_path / ("a'q.pdf" if os.name == "nt" else "a\\b'q.pdf")
    odd.write_bytes(pathlib.Path(sample_path).read_bytes())
    first = leafmark.open(str(odd))
    assert repr(first) == f"Document('{odd}')"
    n = int(repr(first[1]).rsplit("doc# ", 1)[1].rstrip(">"))
    assert repr(first[1]) == f"page 1 of <{odd}, doc# {n}>"
    memory = leafmark.open(stream=odd.read_bytes())
    assert repr(memory) == f"Document('None', <memory, doc# {n + 1}>)"
    assert repr(memory[0]) == f"page 0 of <memory, doc# {n + 1}>"
