// toMarkdown / toMarkdownChunks against the built package (pkg/, resolved through its exports).
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";

import { build, grid, text } from "./pdfgen.mjs";

const require = createRequire(import.meta.url);
const leafmark = require("../pkg");
const pkg = require("../pkg/package.json");

const TABLE =
  grid(72, 600, 100, 20, 3, 3) +
  [["A", "B", "C"], ["1", "2", "3"], ["4", "5", "6"]]
    .flatMap((row, r) => row.map((v, c) => text(80 + 100 * c, 585 - 20 * r, 10, v)))
    .join("");
const SAMPLE = build(
  [
    { content: text(72, 720, 24, "Title Here", "F2") + text(72, 690, 11, "Body text line one is here.") + TABLE },
    { content: text(72, 720, 14, "Second", "F2") + text(72, 700, 11, "Plain body on page two.") },
    { content: text(72, 500, 11, "Rotated page text."), mediabox: [0, 0, 595, 842], rotate: 90 },
  ],
  { info: { Title: "Generated", Author: "Tests" }, outline: [[1, "Title Here", 0], [2, "Second", 1]] },
);
const CHUNK_KEYS = ["metadata", "tocItems", "tables", "images", "graphics", "text", "words"];

test("version is the workspace version", () => {
  assert.equal(leafmark.version(), pkg.version);
});

test("toMarkdown returns the Markdown string", () => {
  const md = leafmark.toMarkdown(SAMPLE);
  assert.equal(typeof md, "string");
  assert.match(md, /^# \*\*Title Here\*\*/);
  assert.match(md, /\|A\|B\|C\|/);
  assert.ok(md.includes("Plain body on page two."));
  assert.equal(leafmark.toMarkdown(SAMPLE.buffer), md, "ArrayBuffer input");
  assert.equal(leafmark.toMarkdown(Buffer.from(SAMPLE)), md, "Buffer input");
  assert.equal(leafmark.toMarkdown(SAMPLE, {}), md);
  assert.equal(leafmark.toMarkdown(SAMPLE, null), md);
});

test("options map onto pymupdf4llm's keywords", () => {
  assert.ok(leafmark.toMarkdown(SAMPLE, { pages: [1], pageSeparators: true }).endsWith("\n\n--- end of page=1 ---\n\n"));
  assert.match(leafmark.toMarkdown(SAMPLE, { pages: [0], tableOutput: "html" }), /<table>/);
  assert.doesNotMatch(leafmark.toMarkdown(SAMPLE, { pages: [0], tableStrategy: null }), /\|A\|B\|C\|/);
  assert.doesNotMatch(leafmark.toMarkdown(SAMPLE, { hdrInfo: false }), /^#/);
  assert.match(leafmark.toMarkdown(SAMPLE, { hdrInfo: "toc" }), /^# /);
  assert.match(leafmark.toMarkdown(SAMPLE, { hdrInfo: { bodyLimit: 30 } }), /^\*\*Title Here\*\*/);
  for (const margins of [0, [0, 0], [0, 0, 0, 0]]) {
    assert.equal(typeof leafmark.toMarkdown(SAMPLE, { margins }), "string");
  }
  assert.equal(leafmark.toMarkdown(SAMPLE, { pages: [-2] }), leafmark.toMarkdown(SAMPLE, { pages: [1] }));
});

test("unknown options are refused by name", () => {
  assert.throws(() => leafmark.toMarkdown(SAMPLE, { page: [0], bogusKey: 1 }), /unknown option\(s\): page, bogusKey/);
  assert.throws(() => leafmark.toMarkdown(SAMPLE, { hdrInfo: { depth: 2 } }), /unknown hdrInfo option: depth/);
  assert.throws(() => leafmark.toMarkdown(SAMPLE, { page_chunks: true }), /unknown option/);
});

test("option values are validated", () => {
  assert.throws(() => leafmark.toMarkdown(SAMPLE, { pages: 0 }), /option pages must be/);
  assert.throws(() => leafmark.toMarkdown(SAMPLE, { pages: [0.5] }), /option pages must be an integer/);
  assert.throws(() => leafmark.toMarkdown(SAMPLE, { margins: [1, 2, 3] }), /one, two or four numbers/);
  assert.throws(() => leafmark.toMarkdown(SAMPLE, { tableOutput: "latex" }), /tableOutput/);
  assert.throws(() => leafmark.toMarkdown(SAMPLE, { ignoreCode: "yes" }), /must be a boolean/);
  assert.throws(() => leafmark.toMarkdown(SAMPLE, { pages: [7] }), /^Error: page 7 not in document$/);
  assert.throws(() => leafmark.toMarkdown(SAMPLE, { writeImages: true }), /phase 2/);
  assert.throws(() => leafmark.toMarkdown(SAMPLE, []), /options must be an object/);
});

test("input errors carry the target's messages", () => {
  assert.throws(() => leafmark.toMarkdown(new Uint8Array()), /^Error: Cannot open empty stream\.$/);
  assert.throws(() => leafmark.toMarkdown(new TextEncoder().encode("hello")), /^Error: Failed to open stream$/);
  assert.throws(() => leafmark.toMarkdown("not bytes"), /Uint8Array or ArrayBuffer/);
});

test("toMarkdownChunks returns page_chunks objects", () => {
  const chunks = leafmark.toMarkdownChunks(SAMPLE);
  assert.equal(chunks.length, 3);
  assert.deepEqual(Object.keys(chunks[0]), CHUNK_KEYS);
  assert.deepEqual(chunks.map((c) => c.metadata.page), [1, 2, 3]);
  const m = chunks[0].metadata;
  assert.deepEqual(Object.keys(m), [
    "format", "title", "author", "subject", "keywords", "creator", "producer",
    "creationDate", "modDate", "trapped", "encryption", "pageCount", "page",
  ]);
  assert.equal(m.title, "Generated");
  assert.equal(m.encryption, null);
  assert.equal(m.pageCount, 3);
  assert.deepEqual(chunks[0].tocItems, [[1, "Title Here", 1]]);
  assert.deepEqual(chunks[0].tables[0], { bbox: [72, 192, 372, 252], rows: 3, columns: 3 });
  assert.equal(chunks.map((c) => c.text).join(""), leafmark.toMarkdown(SAMPLE));
  const words = leafmark.toMarkdownChunks(SAMPLE, { extractWords: true })[0].words;
  assert.equal(words[0].length, 8);
  assert.equal(words[0][4], "Title");
  assert.deepEqual(leafmark.toMarkdownChunks(SAMPLE, { pages: [2, 0] }).map((c) => c.metadata.page), [3, 1]);
});
