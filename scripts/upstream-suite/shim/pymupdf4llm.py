"""`import pymupdf4llm` resolves to leafmark for the upstream-suite run (scripts/upstream-suite).

Written from leafmark's own API: every public leafmark name, and attribute lookups forwarded to
leafmark so a name leafmark does not provide raises AttributeError. Dunder names are not
forwarded: the shim stays a plain module (no ``__path__``, so ``import pymupdf.x`` fails).
"""

from __future__ import annotations

import leafmark as _leafmark
from leafmark import *  # noqa: F401,F403
from leafmark import __version__  # noqa: F401


def __getattr__(name: str) -> object:
    if name.startswith("__"):
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
    return getattr(_leafmark, name)
