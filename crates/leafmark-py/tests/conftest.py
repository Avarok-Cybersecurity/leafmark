"""Shared fixtures. The tests import the INSTALLED leafmark wheel, never the source tree."""

from __future__ import annotations

import os
import sys
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import pdfgen as g  # noqa: E402

for _p in list(sys.path):
    if _p and Path(_p).resolve() == (HERE.parent / "python").resolve():
        sys.path.remove(_p)

import leafmark  # noqa: E402

SOURCE_TREE = (HERE.parent / "python").resolve()


def pytest_configure(config: pytest.Config) -> None:
    installed = Path(leafmark.__file__).resolve()
    if SOURCE_TREE in installed.parents:
        raise pytest.UsageError(f"leafmark imported from the source tree ({installed}); install the wheel")


TITLE_PAGE = (
    g.text(72, 720, 24, "Title Here", "F2")
    + g.text(72, 690, 11, "Body text line one is here.")
    + g.text(72, 676, 11, "Second line of the body text.")
)
TABLE = g.grid(72, 600, 100, 20, 3, 3) + "".join(
    g.text(80 + 100 * c, 585 - 20 * r, 10, v)
    for r, row in enumerate([["A", "B", "C"], ["1", "2", "3"], ["4", "5", "6"]])
    for c, v in enumerate(row)
)
INFO = {"Title": "Generated", "Author": "Tests", "Keywords": "a, b\r\n", "CreationDate": "D:20240102030405+05'30'"}
OUTLINE = [(1, "Title Here", 0), (2, "Second", 1), (1, "Third", 2)]


def sample_bytes() -> bytes:
    """Three pages: a title page with a table and an image, a body page, a rotated page."""
    pages = [
        g.Page(TITLE_PAGE + TABLE, image=True),
        g.Page(g.text(72, 720, 14, "Second", "F2") + g.text(72, 700, 11, "Plain body on page two.")),
        g.Page(g.text(72, 500, 11, "Rotated page text."), mediabox=(0, 0, 595, 842), rotate=90),
    ]
    return g.build(pages, info=INFO, outline=OUTLINE)


def long_bytes(pages: int = 120, lines: int = 45) -> bytes:
    body = []
    for p in range(pages):
        c = g.text(72, 760, 18, f"Section {p}", "F2")
        c += "".join(g.text(72, 740 - 15 * i, 10, f"Line {i} of page {p} with several words of text.") for i in range(lines))
        body.append(g.Page(c))
    return g.build(body)


@pytest.fixture(scope="session")
def sample_path(tmp_path_factory: pytest.TempPathFactory) -> str:
    path = tmp_path_factory.mktemp("pdf") / "sample.pdf"
    path.write_bytes(sample_bytes())
    return str(path)


@pytest.fixture(scope="session")
def long_path(tmp_path_factory: pytest.TempPathFactory) -> str:
    path = tmp_path_factory.mktemp("pdf") / "long.pdf"
    path.write_bytes(long_bytes())
    return str(path)


@pytest.fixture(scope="session")
def locked_bytes() -> bytes:
    page = g.Page(g.text(72, 720, 11, "Secret text"))
    return g.build([page], info={"Title": "Hidden"}, outline=[(1, "Secret text", 0)], encrypt=g.Encryption("user", "owner"))


@pytest.fixture()
def doc(sample_path: str) -> "leafmark.Document":
    d = leafmark.open(sample_path)
    yield d
    d.close()


@pytest.fixture()
def chdir_tmp(tmp_path: Path) -> Path:
    old = os.getcwd()
    os.chdir(tmp_path)
    yield tmp_path
    os.chdir(old)
