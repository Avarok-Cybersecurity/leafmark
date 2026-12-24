"""`TOOLS`: PyMuPDF's process-wide settings object, for the members that concern text extraction.

leafmark records no MuPDF messages, so the message store is always empty (a clean document
leaves it empty in PyMuPDF too). Switches that would change extraction geometry are refused
rather than accepted with no effect. See docs/COMPAT.md, "TOOLS".
"""

from __future__ import annotations

import itertools
from typing import Optional, Union

_REFUSED = "leafmark does not implement TOOLS.{}(True): it would change text geometry"


class TOOLS:
    """A class, not an instance, with static members only (as in PyMuPDF 2.3)."""

    _display: dict = {"errors": 1, "warnings": 0}
    _ids = itertools.count(1)

    @staticmethod
    def mupdf_warnings(reset: Union[bool, int] = 1) -> str:
        return ""

    @staticmethod
    def reset_mupdf_warnings() -> None:
        return None

    @staticmethod
    def _switch(name: str, on: Optional[bool]) -> Union[bool, int]:
        if on is not None:
            TOOLS._display[name] = bool(on)
        return TOOLS._display[name]

    @staticmethod
    def mupdf_display_errors(on: Optional[bool] = None) -> Union[bool, int]:
        return TOOLS._switch("errors", on)

    @staticmethod
    def mupdf_display_warnings(on: Optional[bool] = None) -> Union[bool, int]:
        return TOOLS._switch("warnings", on)

    @staticmethod
    def _refuse(name: str, on: Optional[bool]) -> bool:
        if on:
            raise NotImplementedError(_REFUSED.format(name))
        return False

    @staticmethod
    def set_small_glyph_heights(on: Optional[bool] = None) -> bool:
        return TOOLS._refuse("set_small_glyph_heights", on)

    @staticmethod
    def set_subset_fontnames(on: Optional[bool] = None) -> bool:
        return TOOLS._refuse("set_subset_fontnames", on)

    @staticmethod
    def unset_quad_corrections(on: Optional[bool] = None) -> bool:
        return TOOLS._refuse("unset_quad_corrections", on)

    @staticmethod
    def gen_id() -> int:
        return next(TOOLS._ids)
