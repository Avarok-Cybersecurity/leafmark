# 07 — Standards notes for text extraction (from published specifications only)

Sources: ISO 32000-1:2008 (Adobe's free copy "PDF32000_2008.pdf"; the corpus file `iso32000.pdf`
is that document), ISO 32000-2 / Adobe Supplement for revisions 5–6 of the standard security
handler, the Adobe Glyph List specification, Adobe Technical Notes #5004 (AFM) and #5014
(CMap/CIDFont), the OpenType/TrueType specification. Section numbers are ISO 32000-1 unless
marked. Written in our own words; consult the standard for normative text.

## 1. Text objects, state and matrices (§9.2–§9.4)

| Item | Summary |
|---|---|
| Text object | `BT … ET`; sets text matrix Tm and line matrix Tlm to identity at BT. Text state persists across text objects (it is part of the graphics state, saved by `q`/`Q`). |
| State operators (§9.3) | `Tc` char spacing, `Tw` word spacing, `Tz` horizontal scaling (percent; Th = Tz/100), `TL` leading, `Tf font size`, `Tr` render mode, `Ts` rise. |
| Render modes (§9.3.6) | 0 fill, 1 stroke, 2 fill+stroke, 3 invisible, 4–6 as 0–2 plus add to clip, 7 add to clip only. Invisible text (3) is still "text" for extraction (OCR layers use it). |
| Positioning (§9.4.2) | `tx ty Td` (Tlm = translate×Tlm; Tm = Tlm); `tx ty TD` = `-ty TL` + `Td`; `a b c d e f Tm` sets both matrices; `T*` = `0 -TL Td`. |
| Showing (§9.4.3) | `string Tj`; `string '` = `T*` then `Tj`; `aw ac string "` sets Tw, Tc then `'`; `[ … ] TJ` mixes strings and numbers: a number n moves the position by −n/1000 text-space units scaled by font size (and Th horizontally): negative numbers move right (extra space). |
| Text rendering matrix (§9.4.4) | Trm = [[Tfs·Th, 0], [0, Tfs], [0, Trise]] × Tm × CTM (row-vector convention). A glyph's origin in device space is Trm applied to (0,0). |
| Advance after each glyph (§9.4.4) | Horizontal: tx = ((w0 − Tj/1000)·Tfs + Tc + Tw)·Th; vertical writing: ty = (w1 − Tj/1000)·Tfs + Tc + Tw. w0/w1 are the glyph's displacement in glyph space ÷1000 (from Widths/W/W2 or the font). **Tw applies only to the single-byte character code 32**, for simple fonts and for composite fonts whose CMap maps a 1-byte code 32. |
| Type 3 glyph space | defined by the font's FontMatrix (not fixed 1/1000). |
| Effective size | text space units scale with Tfs and with every matrix; extractors usually report size = Tfs × the scale of (Tm×CTM) — PyMuPDF uses √\|det\| (03 §6.5). |

Extraction consequence: word spaces are rarely encoded as glyphs reliably; an extractor infers
spaces from gaps between consecutive glyph positions (PyMuPDF's thresholds: 03 §7).

## 2. Fonts and dictionaries (§9.5–§9.9)

| Font type | Key entries relevant to extraction |
|---|---|
| Type 1 / MMType1 (§9.6.2) | `BaseFont`, `FirstChar`, `LastChar`, `Widths` (array of LastChar−FirstChar+1 widths, glyph units/1000), `FontDescriptor`, `Encoding` (name or dict), `ToUnicode`. |
| Standard 14 (§9.6.2.2) | Times-Roman, -Bold, -Italic, -BoldItalic; Helvetica, -Bold, -Oblique, -BoldOblique; Courier, -Bold, -Oblique, -BoldOblique; Symbol; ZapfDingbats. Readers must have metrics and substitutes; Widths/FontDescriptor may be omitted for them (deprecated since PDF 1.5). Character sets: Annex D. |
| TrueType (§9.6.3) | as Type 1; `BaseFont` PostScript name; glyph selection through the embedded `cmap` (§9.6.6.4). |
| Font subsets (§9.6.4) | BaseFont prefix of six uppercase letters + `+` (e.g. `JPQRLJ+Arial`); strip for display (PyMuPDF does). |
| Type 3 (§9.6.5) | `FontBBox`, `FontMatrix`, `CharProcs` (glyph name → content stream starting with `d0` or `d1`), **`Encoding` required** (Differences gives glyph names), `FirstChar`/`LastChar`/`Widths`, optional `Resources`, `ToUnicode`. Glyph names are arbitrary, so Unicode only via ToUnicode or AGL-recognisable names. |
| Type 0 (§9.7.6) | `BaseFont`, `Encoding` (predefined CMap name or embedded CMap stream), `DescendantFonts` (one CIDFont), `ToUnicode`. |
| CIDFont (§9.7.4) | `Subtype` CIDFontType0 (CFF) or CIDFontType2 (TrueType); `CIDSystemInfo` {Registry, Ordering, Supplement} (§9.7.3); `FontDescriptor`; `DW` default width (default 1000); `W` widths: entries `c [w1 w2 …]` (consecutive CIDs from c) or `cfirst clast w`; vertical: `DW2` (default `[880 −1000]`), `W2` (`c [w1y v1x v1y …]` or `cfirst clast w1y v1x v1y`); `CIDToGIDMap` (CIDFontType2 only): `/Identity` or a stream of 2-byte big-endian GIDs indexed by CID. |
| CMaps (§9.7.5) | map byte sequences (1–4 bytes, per `codespacerange`) to CIDs; `WMode` 0/1 selects horizontal/vertical. Predefined CMaps (Table 118, §9.7.5.2): ~70 names for Adobe-GB1, -CNS1, -Japan1, -Korea1 (e.g. `GBK-EUC-H`, `UniGB-UCS2-H`, `UniGB-UTF16-H`, `B5pc-H`, `ETen-B5-H`, `UniCNS-UTF16-H`, `90ms-RKSJ-H`, `UniJIS-UCS2-H`, `UniJIS-UTF16-H`, `KSCms-UHC-H`, `UniKS-UTF16-H`, each with a `-V` twin) plus `Identity-H`/`Identity-V` (2-byte code = CID). |
| Font descriptor (§9.8) | `Flags` (§9.8.2): bit 1 FixedPitch, 2 Serif, 3 Symbolic, 4 Script, 6 Nonsymbolic, 7 Italic, 17 AllCap, 18 SmallCap, 19 ForceBold; `Ascent`, `Descent`, `CapHeight`, `ItalicAngle`, `StemV`, `MissingWidth`, `FontBBox`; `FontFile` (Type 1), `FontFile2` (TrueType), `FontFile3` (CFF / OpenType, Subtype `Type1C`, `CIDFontType0C`, `OpenType`). Flags and the font name give the bold/italic/serif/mono hints that PyMuPDF exposes as span flags. |

## 3. Simple-font encodings (§9.6.6, Annex D)

| Encoding | Notes |
|---|---|
| StandardEncoding | Adobe standard Latin; default built-in encoding of most Type 1 text fonts (e.g. code 0x27 = quoteright `’`, 0x60 = quoteleft `‘`, 0xA4 = fraction `⁄`). |
| MacRomanEncoding | Mac OS Roman; code 0xDB stays **currency** (not euro). |
| WinAnsiEncoding | Windows-1252. Annex D notes: euro at 0x80 (PDF 1.3+); Zcaron/zcaron at 0x8E/0x9E (PDF 1.3); **every unused code above 0x20 maps to bullet** (only 0x95 is formally assigned); **0xAD is a second hyphen ("soft hyphen", typographically hyphen)**; **0xA0 is a second space (non-breaking)**. |
| MacExpertEncoding | expert set (small caps, fractions), Annex D.4. |
| PDFDocEncoding | Annex D.3, for text strings outside content streams (Info, outlines), not a font encoding. |
| Symbol, ZapfDingbats | fonts with their own built-in encodings (Annex D.5, D.6); glyph names `alpha`, `a20` … |
| Encoding dictionary | `BaseEncoding` (one of the three names above; absent → font's built-in / Standard for nonsymbolic) + `Differences` array `[code /name /name … code /name …]` (each integer resets the code counter). |
| Rules (§9.6.6.2–.4) | Type 1: base = built-in encoding unless specified; Type 3: Encoding mandatory; TrueType: nonsymbolic fonts use (3,1) Unicode cmap via glyph names → Unicode, or (1,0) Mac cmap via MacRoman codes; symbolic fonts (no Encoding) use (3,0) with codes 0xF000+code or (1,0) directly. |

## 4. Mapping character codes to Unicode (§9.10)

Order defined by §9.10.2:

1. Font has a **ToUnicode** CMap → use it.
2. Simple font with a standard encoding or Differences whose names are standard glyph names →
   look the glyph name up in the Adobe Glyph List (§5 below).
3. Composite font with a predefined CMap (except Identity-H/-V) or whose CIDFont uses Adobe-GB1,
   -CNS1, -Japan1 or -Korea1 → code → CID via the CMap; build the name `Registry-Ordering-UCS2`
   (e.g. `Adobe-Japan1-UCS2`); map CID → Unicode with that CMap.
4. Otherwise the content cannot be determined; the reader may pick any code (PyMuPDF: CID or
   U+FFFD depending on flags, 03 §6.1).

ToUnicode CMaps (§9.10.3, Adobe TN #5014): `begincodespacerange`, `beginbfchar src dst`,
`beginbfrange lo hi dst` (last byte of `dst` increments; must not pass 255) or `lo hi [d1 d2 …]`.
Destinations are UTF-16BE strings up to 512 bytes, so one code can map to several characters
(ligatures `<0060> <00660069>` = "fi") and to surrogate pairs (`<D840DC3E>` = U+2003E).

## 5. Glyph names → Unicode (Adobe Glyph List specification)

Algorithm for a glyph name: drop everything from the first `.`; split the rest at `_` into
components; map each component and concatenate:

- component in the AGL (or, for the ZapfDingbats font, in the ZapfDingbats list) → its value(s);
- `uni` followed by one or more groups of exactly four **uppercase** hex digits, each in
  0000–D7FF or E000–FFFF → those characters (`uni0416` = Ж, `uni00660069` = "fi");
- `u` followed by 4–6 uppercase hex digits in 0000–D7FF or E000–10FFFF → that character
  (`u1F600` = U+1F600; PyMuPDF truncates to U+F600, 05 #5);
- otherwise → nothing.

Files: `glyphlist.txt` (AGL), `aglfn.txt` (AGL for new fonts), `zapfdingbats.txt` in
github.com/adobe-type-tools/agl-aglfn — licence **BSD-3-Clause** (repository LICENSE.md).
Safe to embed in leafmark with the copyright notice and licence text in a NOTICE file.

## 6. CID collections and Unicode maps — licences

| Resource | Where | Licence |
|---|---|---|
| Predefined CMaps (`UniJIS-UTF16-H`, `90ms-RKSJ-H`, …; UCS2 variants marked obsolete in favour of UTF16) | github.com/adobe-type-tools/cmap-resources | BSD-3-Clause |
| CID → Unicode mapping resources for PDF (`pdf2unicode/` for Adobe-GB1, -CNS1, -Japan1, -Korea1, -KR) | github.com/adobe-type-tools/mapping-resources-pdf | BSD-3-Clause |

## 7. Standard 14 metrics (AFM)

Widths (and Ascender/Descender/FontBBox/CapHeight/XHeight, kerning) of the standard 14 fonts come
from Adobe's **Core14 AFM** files (format: Adobe TN #5004; distributed by Adobe as
"Core14_AFMs"). Their licence (stated in the accompanying notice file and in each AFM header)
permits use, copying and distribution for any purpose without charge, with or without
modification, on condition that copyright notices are retained, the AFM files are distributed
together with the notice file, modifications are marked, and the licence paragraph is unchanged.
Implementer: fetch the archive, read the notice yourself and reproduce it in leafmark's NOTICE;
width tables generated from the AFMs then carry the same condition. Note that PyMuPDF's
ascender/descender for the standard 14 (03 §6.5) are *not* the AFM values (Helvetica AFM:
Ascender 718, Descender −207); they come from MuPDF's substitute fonts.

## 8. Marked content and replacement text (§14.6, §14.9.4)

`BMC`/`BDC … EMC` bracket content; `/Span << /ActualText (text) >> BDC … EMC` gives the
replacement text for the enclosed glyphs (text string: PDFDocEncoding or UTF-16BE), used for
ligatures, hyphenation artefacts and decorative glyphs. `/Alt` (alternate description) and `/E`
(expansion of abbreviations) also exist. Tagged PDF adds `ReversedChars` (§14.8.2.3.3) for
right-to-left strings drawn in reverse and Unicode mapping rules (§14.8.2.4.2). Artifacts
(`/Artifact BMC`, §14.8.2.2) mark headers/footers/page numbers — useful hints for header/footer
handling.

## 9. Document outline (§12.3.3) and destinations (§12.3.2)

Catalog `/Outlines` → outline dictionary (`First`, `Last`, `Count`). Each item: `Title` (text
string), `Parent`, `Prev`, `Next`, `First`, `Last`, `Count` (positive = open with that many visible
descendants, negative = closed), `Dest` (explicit destination array, name, or byte string) or `A`
(action, typically GoTo with `D`), optional `C` colour, `F` flags (1 italic, 2 bold). Explicit
destinations: `[page /XYZ left top zoom]`, `/Fit`, `/FitH top`, `/FitV left`, `/FitR l b r t`,
`/FitB`, `/FitBH top`, `/FitBV left`; named destinations resolve via the catalog `/Dests` dict
(PDF 1.1) or the `/Names` → `/Dests` name tree (PDF 1.2+). Guard against cycles in `Next`/`First`.
PyMuPDF's `get_toc()` = depth-first walk producing `[level, title, page(1-based or -1)]` (03 §4).

## 10. Metadata (§14.3) and text strings (§7.9.2.2)

Document information dictionary (trailer `/Info`, §14.3.3): `Title`, `Author`, `Subject`,
`Keywords`, `Creator`, `Producer`, `CreationDate`, `ModDate` (text strings / dates), `Trapped`
(name `True`/`False`/`Unknown`). XMP metadata stream (§14.3.2): catalog `/Metadata`, `Type
/Metadata`, `Subtype /XML`. PyMuPDF's `metadata` reports the Info dictionary (not XMP).
Text strings: PDFDocEncoding, or UTF-16BE beginning with the BOM `FE FF` (PDF 2.0 also allows
UTF-8 with `EF BB BF`). Literal string escapes (§7.3.4.2): `\n \r \t \b \f \( \) \\ \ddd`, a
backslash before end-of-line continues the line.

## 11. Dates (§7.9.4)

`(D:YYYYMMDDHHmmSSOHH'mm)`: `D:` prefix and year required; each later field only if all earlier
ones present; `O` is `+`, `-` or `Z`; the apostrophe after HH only if HH is present, minutes only
after it. Defaults: month and day 01, everything else 0. (PDF 1.7 examples also carry a trailing
apostrophe, `-07'00'`.) PyMuPDF passes date strings through unparsed (03 §3).

## 12. Page tree, inheritance, page boxes and rotation

| Item | Summary |
|---|---|
| Page tree (§7.7.3) | `/Pages` nodes (`Kids`, `Count`, `Parent`) and `/Page` leaves; document order = depth-first order of Kids. Guard against cycles and wrong Count. |
| Inheritable attributes (§7.7.3.4) | `Resources`, `MediaBox`, `CropBox`, `Rotate` — looked up through Parent chain if absent on the page. |
| Page boundaries (§14.11.2) | `MediaBox` (required), `CropBox` (default MediaBox; visible region, intersected with MediaBox), `BleedBox`/`TrimBox`/`ArtBox` (default CropBox). Rectangles may be given with any corner order — normalise. |
| `/Rotate` | multiple of 90, clockwise rotation of the page when displayed, inheritable, default 0. PyMuPDF reports text in the **unrotated** CropBox frame with y down (03 §5) and only treats text as horizontal relative to the **rotated** view in to_markdown (02 A9.1). |

## 13. Encryption: standard security handler (§7.6)

Encryption dictionary (`/Encrypt` in the trailer, §7.6.1–.3): `Filter /Standard`, `V` (algorithm
version), `R` (revision), `Length` (key bits), `O`, `U`, `P` (permissions, signed 32-bit), and for
V≥4 `CF` (crypt filters), `StmF`, `StrF`, `EncryptMetadata` (default true); for R≥5 also `OE`,
`UE`, `Perms`. The first element of the trailer `/ID` array enters the key computation for R≤4.

| V / R | Cipher | Key |
|---|---|---|
| V1 R2 | RC4 | 40 bits |
| V2 R3 | RC4 | 40–128 bits (`Length`) |
| V4 R4 | crypt filters: `/CFM /V2` (RC4) or `/AESV2` (AES-128-CBC) | 128 bits |
| V5 R5 (Adobe extension, deprecated) / R6 (ISO 32000-2) | crypt filter `/AESV3` (AES-256-CBC) | 256 bits |

**Object key (Algorithm 1, R≤4).** MD5 of: file key ‖ low 3 bytes of object number (LE) ‖ low 2
bytes of generation (LE) ‖ for AES the 4 bytes `73 41 6C 54` ("sAlT"); use the first min(n+5, 16)
bytes. Strings and streams are encrypted per object (except the Encrypt dictionary itself,
cross-reference streams and, when EncryptMetadata is false, the metadata stream). AES data =
16-byte IV ‖ CBC ciphertext with PKCS#5 padding. For R5/R6 the file key is used directly
(no per-object derivation).

**Padding string** (32 bytes): `28 BF 4E 5E 4E 75 8A 41 64 00 4E 56 FF FA 01 08 2E 2E 00 B6 D0 68
3E 80 2F 0C A9 FE 64 53 69 7A`. Passwords for R≤4 are PDFDocEncoding bytes, truncated/padded to
32 bytes with this string.

**File key from a user password (Algorithm 2, R2–R4).** MD5 over: padded password ‖ `O` (32
bytes) ‖ `P` as 4 bytes little-endian ‖ `ID[0]` ‖ (R≥4 and EncryptMetadata false: `FF FF FF FF`).
For R≥3 re-hash the first n bytes 50 more times with MD5. Key = first n bytes (n = 5 for R2,
`Length/8` otherwise).

**O value (Algorithm 3).** MD5 of the padded owner password (user password if the owner password
is empty); R≥3: 50 more MD5 iterations; RC4 key = first n bytes. Encrypt the padded user password
with RC4; R≥3: 19 more passes, each with the key XOR-ed bytewise with the pass number 1…19.

**U value.** R2 (Algorithm 4): RC4(file key, padding string). R3/R4 (Algorithm 5): MD5(padding
string ‖ ID[0]), RC4 with the file key, then 19 passes with key XOR i (i = 1…19); append 16
arbitrary bytes (only the first 16 bytes are compared).

**Authenticate user (Algorithm 6).** Compute the file key from the candidate password, compute U,
compare (R2: 32 bytes; R3/R4: first 16).

**Authenticate owner (Algorithm 7).** Derive the RC4 key from the candidate owner password as in
Algorithm 3; decrypt `O` (R2: once; R3+: 20 passes with key XOR i for i = 19 down to 0); the
result is the padded user password; authenticate it as in Algorithm 6.

**R6 (ISO 32000-2 §7.6.4.3.3, Algorithm 2.A/2.B; Adobe Extension Level 8).** Password: Unicode,
SASLprep-normalised, UTF-8, truncated to 127 bytes. `U` and `O` are 48 bytes: 32-byte hash ‖
8-byte validation salt ‖ 8-byte key salt. Hash (Algorithm 2.B): K = SHA-256(password ‖ salt ‖
[48-byte U when computing owner values]); then rounds: K1 = 64 repetitions of (password ‖ K ‖
[U]); E = AES-128-CBC(key = K[0..16], IV = K[16..32], K1) without padding; take the sum of the
first 16 bytes of E mod 3 to choose SHA-256 / SHA-384 / SHA-512 for the next K = hash(E);
continue for at least 64 rounds and until the last byte of E ≤ (round number − 32); result =
first 32 bytes of K. User check: hash(password, U validation salt) == U[0..32]; file key =
AES-256-CBC-decrypt(key = hash(password, U key salt), IV = 0, `UE`) (no padding). Owner check
and key use the O salts plus the 48-byte U, decrypting `OE`. `Perms` (16 bytes) decrypts with
AES-256-ECB under the file key to: P (4 bytes LE) ‖ `FF FF FF FF` ‖ `T`/`F` (EncryptMetadata) ‖
`a d b` ‖ 4 random bytes — verify `adb` and P. **R5** (deprecated) is the same with plain
SHA-256 instead of Algorithm 2.B.

Empty user password documents (very common, e.g. the ISO PDF itself, `Standard V1 R3 40-bit RC4`)
must open transparently by trying the empty password first.

Implementation crypto: RC4, MD5, AES-128/256, SHA-256/384/512 — implement or take from
permissively licensed crates (RustCrypto, MIT/Apache-2.0). Public-key security handlers (§7.6.4)
are out of scope.

## 14. Patents

- ISO 32000-1:2008 Foreword (page viii) states that ISO was told compliance **may involve patents
  owned by Adobe Systems Incorporated** concerning the creation, modification, display and
  processing of PDF files; ISO takes no position on them; the holder assured ISO it would license
  them on reasonable and non-discriminatory terms. Adobe additionally published a royalty-free
  "Public Patent License" for implementations of ISO 32000-1 (Adobe's PDF patent licence page);
  the implementer should link to it in leafmark's documentation.
- We know of no patents specifically covering extraction of text from PDF files (reading content
  streams, font encodings and Unicode mapping are described in the public standard). This is not
  legal advice; the owner should treat it as a non-exhaustive statement.
- The cryptographic algorithms used (RC4, MD5, AES, SHA-2) are unencumbered.
