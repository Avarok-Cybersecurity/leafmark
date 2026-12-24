"""Tiny PDF writer for the tests: uncompressed pages with standard-14 text, optional ruled
tables, images, outline, Info dictionary and RC4-40 (V1 R2) encryption. No binary fixtures."""

from __future__ import annotations

import hashlib
from dataclasses import dataclass, field
from typing import Optional, Sequence

FONTS = {"F1": "Helvetica", "F2": "Helvetica-Bold", "F3": "Courier"}
PAD = bytes.fromhex(
    "28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A"
)


def esc(s: str) -> str:
    return s.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")


def text(x: float, y: float, size: float, s: str, font: str = "F1") -> str:
    return f"BT /{font} {size} Tf {x} {y} Td ({esc(s)}) Tj ET\n"


def grid(x0: float, y0: float, col_w: float, row_h: float, cols: int, rows: int) -> str:
    """Stroked ruling lines of a cols x rows table whose top-left corner is (x0, y0)."""
    out = ["0.5 w\n"]
    for r in range(rows + 1):
        y = y0 - r * row_h
        out.append(f"{x0} {y} m {x0 + cols * col_w} {y} l S\n")
    for c in range(cols + 1):
        x = x0 + c * col_w
        out.append(f"{x} {y0} m {x} {y0 - rows * row_h} l S\n")
    return "".join(out)


@dataclass
class Page:
    content: str = ""
    mediabox: Sequence[float] = (0, 0, 612, 792)
    cropbox: Optional[Sequence[float]] = None
    rotate: int = 0
    image: bool = False


@dataclass
class Encryption:
    user: str
    owner: str
    permissions: int = -4


@dataclass
class _Writer:
    key: Optional[bytes] = None
    objects: list = field(default_factory=list)

    def reserve(self) -> int:
        self.objects.append(b"")
        return len(self.objects)

    def set(self, num: int, body: bytes) -> None:
        self.objects[num - 1] = body

    def crypt(self, num: int, data: bytes) -> bytes:
        if self.key is None:
            return data
        k = hashlib.md5(self.key + num.to_bytes(3, "little") + b"\0\0").digest()
        return rc4(k[: min(len(self.key) + 5, 16)], data)

    def string(self, num: int, s: str) -> bytes:
        raw = s.encode("latin-1") if all(ord(c) < 256 for c in s) else (
            b"\xfe\xff" + s.encode("utf-16-be")
        )
        return b"<" + self.crypt(num, raw).hex().encode() + b">"

    def stream(self, num: int, dict_extra: str, data: bytes) -> None:
        enc = self.crypt(num, data)
        head = f"<< /Length {len(enc)} {dict_extra} >>\nstream\n".encode()
        self.set(num, head + enc + b"\nendstream")


def rc4(key: bytes, data: bytes) -> bytes:
    s = list(range(256))
    j = 0
    for i in range(256):
        j = (j + s[i] + key[i % len(key)]) % 256
        s[i], s[j] = s[j], s[i]
    out = bytearray()
    i = j = 0
    for b in data:
        i = (i + 1) % 256
        j = (j + s[i]) % 256
        s[i], s[j] = s[j], s[i]
        out.append(b ^ s[(s[i] + s[j]) % 256])
    return bytes(out)


def _pad(pw: str) -> bytes:
    return (pw.encode("latin-1") + PAD)[:32]


def _encrypt_dict(e: Encryption, file_id: bytes) -> tuple:
    o = rc4(hashlib.md5(_pad(e.owner)).digest()[:5], _pad(e.user))
    p = e.permissions.to_bytes(4, "little", signed=True)
    key = hashlib.md5(_pad(e.user) + o + p + file_id).digest()[:5]
    u = rc4(key, PAD)
    body = f"<< /Filter /Standard /V 1 /R 2 /Length 40 /P {e.permissions} /O <{o.hex()}> /U <{u.hex()}> >>"
    return key, body.encode()


def _outline(w: _Writer, items: Sequence[tuple], page_nums: list) -> int:
    root = w.reserve()
    nums = [w.reserve() for _ in items]
    parents = []
    stack: list = []
    for i, (lvl, _, _) in enumerate(items):
        while stack and items[stack[-1]][0] >= lvl:
            stack.pop()
        parents.append(stack[-1] if stack else None)
        stack.append(i)
    for i, (lvl, title, page) in enumerate(items):
        par = parents[i]
        sibs = [k for k in range(len(items)) if parents[k] == par]
        kids = [k for k in range(len(items)) if parents[k] == i]
        pos = sibs.index(i)
        parts = [b"<< /Title ", w.string(nums[i], title)]
        parts.append(f" /Parent {nums[par] if par is not None else root} 0 R".encode())
        if pos > 0:
            parts.append(f" /Prev {nums[sibs[pos - 1]]} 0 R".encode())
        if pos + 1 < len(sibs):
            parts.append(f" /Next {nums[sibs[pos + 1]]} 0 R".encode())
        if kids:
            parts.append(f" /First {nums[kids[0]]} 0 R /Last {nums[kids[-1]]} 0 R /Count {len(kids)}".encode())
        parts.append(f" /Dest [{page_nums[page]} 0 R /XYZ 0 792 0] >>".encode())
        w.set(nums[i], b"".join(parts))
    top = [k for k in range(len(items)) if parents[k] is None]
    w.set(root, f"<< /Type /Outlines /First {nums[top[0]]} 0 R /Last {nums[top[-1]]} 0 R /Count {len(top)} >>".encode())
    return root


def build(
    pages: Sequence[Page],
    info: Optional[dict] = None,
    outline: Sequence[tuple] = (),
    encrypt: Optional[Encryption] = None,
    version: str = "1.7",
) -> bytes:
    """`outline` items are `(level, title, 0-based page)` in depth-first order."""
    file_id = hashlib.md5(repr((pages, info, outline)).encode()).digest()
    w = _Writer()
    enc_body = None
    if encrypt is not None:
        w.key, enc_body = _encrypt_dict(encrypt, file_id)
    catalog, pages_num = w.reserve(), w.reserve()
    fonts = {name: w.reserve() for name in FONTS}
    for name, num in fonts.items():
        w.set(num, f"<< /Type /Font /Subtype /Type1 /BaseFont /{FONTS[name]} /Encoding /WinAnsiEncoding >>".encode())
    font_res = " ".join(f"/{n} {num} 0 R" for n, num in fonts.items())
    page_nums = [w.reserve() for _ in pages]
    for p, num in zip(pages, page_nums):
        content = w.reserve()
        xobj = ""
        if p.image:
            im = w.reserve()
            w.stream(im, "/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 8", bytes(range(12)))
            xobj = f"/XObject << /Im1 {im} 0 R >>"
        body = p.content + ("q 200 0 0 150 100 400 cm /Im1 Do Q\n" if p.image else "")
        w.stream(content, "", body.encode("latin-1"))
        extra = f" /Rotate {p.rotate}" if p.rotate else ""
        if p.cropbox is not None:
            extra += " /CropBox [{} {} {} {}]".format(*p.cropbox)
        mb = " ".join(str(v) for v in p.mediabox)
        w.set(num, f"<< /Type /Page /Parent {pages_num} 0 R /MediaBox [{mb}]{extra} /Resources << /Font << {font_res} >> {xobj} >> /Contents {content} 0 R >>".encode())
    kids = " ".join(f"{n} 0 R" for n in page_nums)
    w.set(pages_num, f"<< /Type /Pages /Kids [{kids}] /Count {len(pages)} >>".encode())
    cat_extra = ""
    if outline:
        cat_extra = f" /Outlines {_outline(w, outline, page_nums)} 0 R /PageMode /UseOutlines"
    w.set(catalog, f"<< /Type /Catalog /Pages {pages_num} 0 R{cat_extra} >>".encode())
    trailer_extra = ""
    if info:
        inum = w.reserve()
        w.set(inum, b"<< " + b" ".join(f"/{k} ".encode() + w.string(inum, v) for k, v in info.items()) + b" >>")
        trailer_extra += f" /Info {inum} 0 R"
    if enc_body is not None:
        enum_ = w.reserve()
        w.set(enum_, enc_body)
        trailer_extra += f" /Encrypt {enum_} 0 R"
    out = bytearray(f"%PDF-{version}\n%\xe2\xe3\xcf\xd3\n".encode("latin-1"))
    offsets = []
    for i, body in enumerate(w.objects, 1):
        offsets.append(len(out))
        out += f"{i} 0 obj\n".encode() + body + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(w.objects) + 1}\n0000000000 65535 f \n".encode()
    out += b"".join(f"{o:010d} 00000 n \n".encode() for o in offsets)
    out += f"trailer\n<< /Size {len(w.objects) + 1} /Root {catalog} 0 R{trailer_extra} /ID [<{file_id.hex()}> <{file_id.hex()}>] >>\nstartxref\n{xref}\n%%EOF\n".encode()
    return bytes(out)
