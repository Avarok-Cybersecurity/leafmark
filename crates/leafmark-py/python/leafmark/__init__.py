"""leafmark: pure-Rust PDF text and Markdown extraction.

A drop-in for the supported surface of pymupdf4llm (classic engine) and PyMuPDF's text API::

    import leafmark as pymupdf4llm
    md = pymupdf4llm.to_markdown("paper.pdf")

    import leafmark as pymupdf
    with pymupdf.open("paper.pdf") as doc:
        text = doc[0].get_text()

leafmark adds one keyword, ``threads``: ``None`` (the default) uses every core available to the
process (see ``default_threads()``), ``1`` runs single-threaded; the output is identical for
every value. Extraction releases the GIL.
"""

from __future__ import annotations

import inspect as _inspect
from typing import Any as _Any, NoReturn as _NoReturn

from . import _leafmark as _ext
from ._leafmark import (  # noqa: F401  (re-exported)
    Document,
    EmptyFileError,
    FileDataError,
    FileNotFoundError,
    IdentifyHeaders,
    Page,
    Point,
    Rect,
    TocHeaders,
    default_threads,
    open,
)
from ._tools import TOOLS  # noqa: F401  (re-exported)

__version__: str = _ext.__version__
version: str = __version__
VERSION: str = __version__
version_tuple: tuple = tuple(int(p) for p in __version__.split(".") if p.isdigit())

for _name in dir(_ext):
    if _name.startswith(("TEXT_", "TEXTFLAGS_")):
        globals()[_name] = getattr(_ext, _name)

_LAYOUT_ONLY = "Function '{}' is only available in PyMuPDF-Layout mode"


def to_markdown(doc: _Any, **kwargs: _Any) -> _Any:
    """pymupdf4llm's classic ``to_markdown``: a ``str``, or ``list[dict]`` with ``page_chunks``.

    ``doc`` is a path, a ``leafmark.Document`` or any object with ``tobytes()`` (such as a
    ``pymupdf.Document``). ``threads=None`` uses every available core; ``threads=1`` runs on the
    calling thread. ``write_images``/``embed_images`` need page rendering (phase 2) and raise
    ``NotImplementedError``. Unknown keywords are ignored, as pymupdf4llm ignores them.
    """
    return _ext.to_markdown(doc, **kwargs)


def _signature() -> _inspect.Signature:
    params = [_inspect.Parameter("doc", _inspect.Parameter.POSITIONAL_OR_KEYWORD)]
    params += [
        _inspect.Parameter(name, _inspect.Parameter.KEYWORD_ONLY, default=value)
        for name, value in _ext._markdown_defaults().items()
    ]
    params.append(_inspect.Parameter("kwargs", _inspect.Parameter.VAR_KEYWORD))
    return _inspect.Signature(params)


to_markdown.__signature__ = _signature()  # type: ignore[attr-defined]


def use_layout(yes: object) -> None:
    """Engine switch. leafmark is the classic engine: ``use_layout(False)`` is accepted,
    ``use_layout(True)`` raises ``NotImplementedError``."""
    if yes:
        raise NotImplementedError(
            "leafmark implements pymupdf4llm's classic engine only; the layout engine depends on "
            "PyMuPDF-Layout's machine-learned model. Call use_layout(False) or leave it unset."
        )


def to_text(doc: _Any, **kwargs: _Any) -> _NoReturn:
    """Layout-mode only in pymupdf4llm; raises its classic-mode ``NotImplementedError``."""
    raise NotImplementedError(_LAYOUT_ONLY.format("to_text"))


def to_json(doc: _Any, **kwargs: _Any) -> _NoReturn:
    """Layout-mode only in pymupdf4llm; raises its classic-mode ``NotImplementedError``."""
    raise NotImplementedError(_LAYOUT_ONLY.format("to_json"))


def to_chunks(doc: _Any, **kwargs: _Any) -> _NoReturn:
    """Layout-mode only in pymupdf4llm; raises its classic-mode ``NotImplementedError``."""
    raise NotImplementedError(_LAYOUT_ONLY.format("to_chunks"))


del _name
