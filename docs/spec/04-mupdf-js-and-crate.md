# 04 — Text-extraction surface of npm `mupdf` and the Rust `mupdf` crate

Scope: signatures and documented behaviour only. Gathered from the published TypeScript
declarations (`dist/mupdf.d.ts`), the MuPDF documentation site and docs.rs signature pages
(no implementation source). Purpose: naming guidance for leafmark's wasm and Rust APIs.
Both packages are AGPL-licensed: they are naming references only, never dependencies.

## A. npm `mupdf` (MuPDF.js)

| Fact | Value |
|---|---|
| npm `latest` | 1.28.6 (docs site already shows 1.28.7) |
| Licence (registry metadata) | `AGPL-3.0-or-later` |
| Types entry | `./dist/mupdf.d.ts` |
| Geometry | plain tuples: `Rect` = `[x0,y0,x1,y1]`, `Point` = `[x,y]`, `Quad` = 8 numbers, `Matrix` = 6 numbers |
| `PageBox` | `"MediaBox" \| "CropBox" \| "BleedBox" \| "TrimBox" \| "ArtBox"` |

### Document

| Member | Signature | Behaviour |
|---|---|---|
| `Document.openDocument` (static) | `(from: Buffer \| ArrayBuffer \| Uint8Array \| Stream \| string, magic?: string): Document` | `magic` is a MIME type or a file extension; the documented default is `"application/pdf"`. |
| `countPages` | `(): number` | page count |
| `loadPage` | `(index: number): PDFPage \| Page` | 0-based |
| `needsPassword` | `(): boolean` | |
| `authenticatePassword` | `(password: string): number` | bit field: 0 = failed, 1 = no password needed, 2 = user password OK, 4 = owner password OK, 6 = both |
| `hasPermission` | `(perm): boolean` | perms: `"print" "copy" "edit" "annotate" "form" "accessibility" "assemble" "print-hq"` |
| `getMetaData` | `(key: string): string \| undefined` | missing key gives undefined (docs disagree: one place says null) |
| `loadOutline` | `(): OutlineItem[] \| null` | nested |
| `resolveLink` | `(link: string \| Link): number` | link URI → page index |
| `isPDF` | `(): boolean` | |

Metadata keys (`Document.META_*` constants): `"format"`, `"encryption"`, `"info:Author"`,
`"info:Title"`, `"info:Subject"`, `"info:Keywords"`, `"info:Creator"`, `"info:Producer"`,
`"info:CreationDate"`, `"info:ModDate"`.

`OutlineItem` = `{ title: string|undefined, uri: string|undefined, open: boolean, down?: OutlineItem[], page?: number }`.

### Page / StructuredText

| Member | Signature | Behaviour |
|---|---|---|
| `Page.getBounds` | `(box?: PageBox): Rect` | |
| `Page.getLabel` | `(): string` | page label |
| `Page.toStructuredText` | `(options: string): StructuredText` | option string, see below |
| `Page.search` | `(needle: string, options): Quad[][]` | one quad array per hit |
| `Page.getLinks` | `(): Link[]` | `Link.getBounds/getURI/isExternal` |
| `StructuredText.asText` | `(): string` | plain text |
| `StructuredText.asJSON` | `(scale?: number): string` | coordinates multiplied by `scale` |
| `StructuredText.asHTML` | `(id: number): string` | top div id `"page"+id` |
| `StructuredText.walk` | `(walker): void` | callbacks below |
| `StructuredText.search/highlight/copy/snap` | | selection helpers |

Option-string syntax: comma-separated `key=value` pairs (quotes allowed), or a `?query` string, or a
JSON object; booleans accept `true/yes/on/enable/1` and `false/no/off/disable/0`; an empty value
means true.

Structured-text option keys: `preserve-images`, `preserve-ligatures`, `preserve-spans`,
`preserve-whitespace`, `inhibit-spaces`, `paragraph-break`, `dehyphenate`, `ignore-actualtext`,
`use-cid-for-unknown-unicode`, `use-gid-for-unknown-unicode`, `accurate-bboxes`,
`accurate-ascenders`, `accurate-side-bearings`, `collect-styles`, `clip`, `clip-rect=x0:y0:x1:y1`,
`structured`, `vectors`, `lazy-vectors`, `fuzzy-vectors`, `segment`, `table-hunt`.
These names map one-to-one onto PyMuPDF's `TEXT_*` flags (03 §6).

`asJSON` documented shape (note: boxes are `{x,y,w,h}`, not corners):

```
{ "blocks": [ { "type": "text"|"image", "bbox": {x,y,w,h},
                "lines": [ { "wmode": 0|1, "bbox": {x,y,w,h},
                             "font": {"name","family": "serif"|"sans-serif"|"monospace",
                                      "weight": "normal"|"bold", "style": "normal"|"italic", "size"},
                             "x", "y",          // origin of the line's first char
                             "text": string } ] } ] }
```

Walker callbacks (all optional): `beginTextBlock(bbox)`, `endTextBlock()`,
`beginLine(bbox, wmode, direction)`, `endLine()`,
`onChar(c, origin, font, size, quad, color, flags)`, `onImageBlock(bbox, transform, image)`,
`onVector(bbox, {isStroked,isRectangle}, color)`, and (docs only) `beginStruct/endStruct`.
`Font` offers `getName()`, `isMono()`, `isSerif()`, `isBold()`, `isItalic()`.

## B. Rust crate `mupdf`

| Fact | Value |
|---|---|
| Version | 0.8.0 (published 2026-06-22) |
| Licence (crates.io) | `AGPL-3.0` |
| Errors | every fallible call returns `Result<_, mupdf::Error>` |
| Geometry | structs: `Rect {x0,y0,x1,y1: f32}`, `Point {x,y}`, `Quad {ul,ur,ll,lr}` |

### Document

| Item | Signature |
|---|---|
| `Document::open` | `fn open<P: AsRef<Path> + ?Sized>(p: &P) -> Result<Self>` |
| `Document::from_bytes` | `fn from_bytes(bytes: &[u8], magic: &str) -> Result<Self>` |
| `needs_password` | `fn needs_password(&self) -> Result<bool>` |
| `authenticate` | `fn authenticate(&mut self, password: &str) -> Result<bool>` (bool, unlike the JS bit field) |
| `page_count` | `fn page_count(&self) -> Result<i32>` |
| `load_page` | `fn load_page(&self, page_no: i32) -> Result<Page>` |
| `pages` | `fn pages(&self) -> Result<PageIter<'_>>` yielding `Result<Page>` |
| `metadata` | `fn metadata(&self, name: MetadataName) -> Result<String>` |
| `outlines` | `fn outlines(&self) -> Result<Vec<Outline>>` |
| `resolve_link` | `fn resolve_link(&self, uri: &str) -> Result<Option<LinkDestination>>` |

`MetadataName`: `Format, Encryption, Author, Title, Producer, Creator, CreationDate, ModDate, Subject, Keywords`.
`Outline { title: String, uri: Option<String>, dest: Option<LinkDestination>, down: Vec<Outline> }`;
`LinkDestination { loc: Location { chapter, page_in_chapter, page_number: u32 }, kind: DestinationKind }`.

### Page / TextPage

| Item | Signature |
|---|---|
| `Page::bounds` | `fn bounds(&self) -> Result<Rect>` |
| `Page::to_text_page` | `fn to_text_page(&self, flags: TextPageFlags) -> Result<TextPage>` |
| `Page::text` | `fn text(&self, options: TextExtractOptions) -> Result<String>` (`TextExtractOptions { flags }`) |
| `Page::words` | `fn words(&self, options) -> Result<Vec<TextWord>>`; `TextWord {text, bounds, block, line, word}` |
| `TextPage::to_text / to_json(scale) / to_html(id, full) / to_xhtml(id) / to_xml(id)` | `Result<String>` |
| `TextPage::blocks` | iterator of `TextBlock { type(), bounds(), lines(), ctm(), image() }` |
| `TextLine` | `bounds()`, `wmode()`, `chars()` |
| `TextChar` | `char() -> Option<char>`, `origin()`, `size()`, `quad()`, `argb()`, `flags()`, `font()` |
| `TextPage::structured()` | owned snapshot: blocks → lines (`bounds, wmode, text, chars`) → chars (`ch, origin, quad, size, argb, flags`) |

`TextBlockType`: `Text=0, Image=1, Struct=2, Vector=3, Grid=4`. `WriteMode`: `Horizontal=0, Vertical=1`.
`TextPageFlags` (bitflags u32): `PRESERVE_LIGATURES, PRESERVE_WHITESPACE, PRESERVE_IMAGES,
INHIBIT_SPACES, DEHYPHENATE, PRESERVE_SPANS, PARAGRAPH_BREAK, CLIP, COLLECT_STRUCTURE,
COLLECT_VECTORS, COLLECT_STYLES, USE_CID_FOR_UNKNOWN_UNICODE, USE_GID_FOR_UNKNOWN_UNICODE,
IGNORE_ACTUALTEXT, ACCURATE_BBOXES, ACCURATE_ASCENDERS, ACCURATE_SIDE_BEARINGS, SEGMENT, TABLE_HUNT`.
`TextCharFlags`: `STRIKEOUT, UNDERLINE, SYNTHETIC, BOLD, FILLED, STROKED, CLIPPED, UNICODE_IS_CID,
UNICODE_IS_GID, SYNTHETIC_LARGE`.

## Naming recommendations for leafmark (non-normative)

- Rust: `Document::open(path)`, `Document::from_bytes(bytes)`, `page_count()`, `load_page(i)`,
  `metadata()`, `toc()`/`outlines()`, `Page::bounds()`, `Page::text(flags)`, `Page::words(flags)`,
  `TextPage` with blocks → lines → spans → chars; `TextPageFlags` names as above (identical
  to the PyMuPDF `TEXT_*` names without the prefix, see 03 §6).
- wasm/JS: mirror MuPDF.js casing (`openDocument`, `countPages`, `loadPage`, `getMetaData`,
  `loadOutline`, `toStructuredText(options).asJSON()/asText()`), with option strings using the
  hyphenated keys above, plus leafmark-native `toMarkdown(options)`.
