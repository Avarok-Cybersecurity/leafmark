"""leafmark.Page, get_text and get_text_pages, Rect/Point, constants (spec 03 §5-6)."""

from __future__ import annotations

import json

import pytest

import leafmark
import pdfgen as g

SPAN_KEYS = [
    "size", "flags", "bidi", "char_flags", "font", "color", "alpha", "ascender", "descender",
    "text", "origin", "bbox",
]
IMAGE_KEYS = [
    "type", "number", "bbox", "width", "height", "ext", "colorspace", "xres", "yres", "bpc",
    "transform", "size", "image", "mask",
]


def test_geometry() -> None:
    pages = [g.Page(cropbox=(100, 100, 500, 700)), g.Page(mediabox=(0, 0, 595, 842), rotate=90)]
    d = leafmark.open(stream=g.build(pages))
    crop, rot = d[0], d[1]
    assert crop.cropbox == leafmark.Rect(100.0, 92.0, 500.0, 692.0)
    assert crop.mediabox == (0.0, 0.0, 612.0, 792.0) and crop.rect == (0, 0, 400, 600)
    assert rot.rotation == 90 and rot.rect == (0, 0, 842, 595) and rot.bound() == rot.rect
    assert rot.parent.page_count == 2


def test_rect_and_point() -> None:
    r = leafmark.Rect(1, 2, 4, 8)
    assert repr(r) == "Rect(1.0, 2.0, 4.0, 8.0)" and tuple(r) == (1.0, 2.0, 4.0, 8.0)
    assert (r.x0, r.y0, r.x1, r.y1, r.width, r.height) == (1, 2, 4, 8, 3, 6)
    assert len(r) == 4 and r[-1] == 8.0 and r == [1, 2, 4, 8] and r != (0, 0, 0, 0)
    x0, y0, x1, y1 = r
    assert leafmark.Rect((x0, y0, x1, y1)) == r and leafmark.Rect() == (0, 0, 0, 0)
    assert r.tl == leafmark.Point(1, 2) and r.br == (4, 8) and not r.is_empty
    p = leafmark.Point(1.5, 2)
    assert repr(p) == "Point(1.5, 2.0)" and list(p) == [1.5, 2.0] and p[1] == 2.0
    with pytest.raises(IndexError):
        r[4]
    with pytest.raises(ValueError):
        leafmark.Rect(1, 2, 3)


def test_text_and_flags(doc: leafmark.Document) -> None:
    text = doc[0].get_text()
    assert text.startswith("Title Here\nBody text line one is here.\n")
    assert "\n\n" not in text and text.endswith("\n")
    assert doc[0].get_text("TEXT") == text
    assert doc[0].get_text(flags=leafmark.TEXTFLAGS_TEXT) == text


def test_hyphen_flag() -> None:
    c = g.text(72, 720, 11, "English-") + g.text(72, 707, 11, "to-German")
    page = leafmark.open(stream=g.build([g.Page(c)]))[0]
    assert page.get_text() == "English-\nto-German\n"
    assert page.get_text(flags=leafmark.TEXTFLAGS_TEXT | leafmark.TEXT_DEHYPHENATE) == "Englishto-German\n"


def test_blocks_and_words(doc: leafmark.Document) -> None:
    blocks = doc[0].get_text("blocks")
    assert all(isinstance(b, tuple) and len(b) == 7 for b in blocks)
    x0, y0, x1, y1, text, number, kind = blocks[0]
    assert text == "Title Here\n" and (number, kind) == (0, 0) and x0 < x1 and y0 < y1
    words = doc[0].get_text("words")
    assert all(isinstance(w, tuple) and len(w) == 8 for w in words)
    assert [w[4] for w in words[:2]] == ["Title", "Here"] and words[1][7] == 1
    assert "here" in [w[4] for w in doc[0].get_text("words", delimiters=".")]
    assert [b[4] for b in doc[0].get_text("blocks", sort=True)][0] == "Title Here\n"


def test_dict_shape(doc: leafmark.Document) -> None:
    d = doc[0].get_text("dict")
    assert list(d) == ["width", "height", "blocks"] and (d["width"], d["height"]) == (612.0, 792.0)
    text_block = d["blocks"][0]
    assert list(text_block) == ["type", "number", "flags", "bbox", "lines"]
    line = text_block["lines"][0]
    assert list(line) == ["spans", "wmode", "dir", "bbox"] and line["dir"] == (1.0, 0.0)
    span = line["spans"][0]
    assert list(span) == SPAN_KEYS
    assert span["text"] == "Title Here" and span["font"] == "Helvetica-Bold" and span["size"] == 24.0
    assert span["flags"] & leafmark.TEXT_FONT_BOLD
    images = [b for b in d["blocks"] if b["type"] == 1]
    assert images and list(images[0]) == IMAGE_KEYS and isinstance(images[0]["image"], bytes)
    assert not [b for b in doc[0].get_text("dict", flags=leafmark.TEXTFLAGS_TEXT)["blocks"] if b["type"] == 1]


def test_rawdict_and_json(doc: leafmark.Document) -> None:
    raw = doc[0].get_text("rawdict")["blocks"][0]["lines"][0]["spans"][0]
    assert list(raw) == [k if k != "text" else "chars" for k in SPAN_KEYS]
    assert list(raw["chars"][0]) == ["origin", "bbox", "c", "synthetic"] and raw["chars"][0]["c"] == "T"
    flags = leafmark.TEXTFLAGS_TEXT
    js = doc[0].get_text("json", flags=flags)
    assert js == json.dumps(doc[0].get_text("dict", flags=flags), indent=1, separators=(",", ":"))
    assert json.loads(doc[0].get_text("json"))["blocks"]
    assert json.loads(doc[0].get_text("rawjson"))["blocks"][0]["lines"][0]["spans"][0]["chars"]


def test_clip(doc: leafmark.Document) -> None:
    clipped = doc[0].get_text(clip=(0, 0, 300, 70))
    assert clipped == "Title Here\n"
    assert doc[0].get_text(clip=leafmark.Rect(0, 0, 300, 70)) == clipped


def test_option_errors(doc: leafmark.Document) -> None:
    with pytest.raises(AssertionError) as info:
        doc[0].get_text("bogus")
    assert str(info.value) == ""
    for option in ("html", "xhtml", "xml"):
        with pytest.raises(NotImplementedError, match=option):
            doc[0].get_text(option)
    with pytest.raises(NotImplementedError, match="textpage"):
        doc[0].get_text(textpage=object())
    with pytest.raises(NotImplementedError, match="sort"):
        doc[0].get_text("dict", sort=True)


@pytest.mark.parametrize("option", ["text", "blocks", "words", "dict", "rawdict", "json"])
def test_get_text_pages_matches_per_page(doc: leafmark.Document, option: str) -> None:
    per_page = [p.get_text(option) for p in doc]
    assert doc.get_text_pages(option) == per_page
    assert doc.get_text_pages(option, threads=1) == per_page
    assert doc.get_text_pages(option, threads=3) == per_page


def test_get_text_pages_arguments(doc: leafmark.Document) -> None:
    flags = leafmark.TEXTFLAGS_TEXT | leafmark.TEXT_DEHYPHENATE
    assert doc.get_text_pages(flags=flags) == [p.get_text(flags=flags) for p in doc]
    assert doc.get_text_pages("words", sort=True) == [p.get_text("words", sort=True) for p in doc]
    with pytest.raises(ValueError, match="threads"):
        doc.get_text_pages(threads=0)


def test_constants() -> None:
    expected = {
        "TEXT_PRESERVE_LIGATURES": 1, "TEXT_PRESERVE_WHITESPACE": 2, "TEXT_PRESERVE_IMAGES": 4,
        "TEXT_INHIBIT_SPACES": 8, "TEXT_DEHYPHENATE": 16, "TEXT_PRESERVE_SPANS": 32, "TEXT_CLIP": 64,
        "TEXT_MEDIABOX_CLIP": 64, "TEXT_CID_FOR_UNKNOWN_UNICODE": 128, "TEXT_COLLECT_STRUCTURE": 256,
        "TEXT_ACCURATE_BBOXES": 512, "TEXT_COLLECT_VECTORS": 1024, "TEXT_IGNORE_ACTUALTEXT": 2048,
        "TEXT_SEGMENT": 4096, "TEXT_PARAGRAPH_BREAK": 8192, "TEXT_TABLE_HUNT": 16384,
        "TEXT_COLLECT_STYLES": 32768, "TEXT_USE_GID_FOR_UNKNOWN_UNICODE": 65536,
        "TEXT_CLIP_RECT": 131072, "TEXT_ACCURATE_ASCENDERS": 262144,
        "TEXT_ACCURATE_SIDE_BEARINGS": 524288, "TEXT_LAZY_VECTORS": 1048576,
        "TEXT_FUZZY_VECTORS": 2097152, "TEXTFLAGS_TEXT": 195, "TEXTFLAGS_WORDS": 195,
        "TEXTFLAGS_BLOCKS": 195, "TEXTFLAGS_XML": 195, "TEXTFLAGS_DICT": 199,
        "TEXTFLAGS_RAWDICT": 199, "TEXTFLAGS_HTML": 199, "TEXTFLAGS_XHTML": 199,
        "TEXTFLAGS_SEARCH": 210, "TEXT_FONT_SUPERSCRIPT": 1, "TEXT_FONT_ITALIC": 2,
        "TEXT_FONT_SERIFED": 4, "TEXT_FONT_MONOSPACED": 8, "TEXT_FONT_BOLD": 16,
        "TEXT_ALIGN_JUSTIFY": 3, "TEXT_ENCODING_CYRILLIC": 2, "TEXT_OUTPUT_XHTML": 4,
    }
    for name, value in expected.items():
        assert getattr(leafmark, name) == value, name
