// The MuPDF.js-shaped subset: Document, Page, StructuredText (spec 04 §A).
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";

import { build, text } from "./pdfgen.mjs";

const require = createRequire(import.meta.url);
const { Document, Page, StructuredText } = require("../pkg");

const SAMPLE = build(
  [
    { content: text(72, 720, 24, "Title Here", "F2") + text(72, 690, 11, "Body text line one.") },
    { content: text(150, 650, 11, "English-") + text(150, 637, 11, "to-German"), cropbox: [100, 100, 500, 700] },
    { content: text(72, 500, 11, "Rotated."), mediabox: [0, 0, 595, 842], rotate: 90 },
  ],
  {
    info: { Title: "Generated", Author: "Tests", CreationDate: "D:20240102030405+05'30'" },
    outline: [[1, "Title Here", 0], [2, "Child", 1], [1, "Third", 2]],
  },
);
const LOCKED = build([{ content: text(72, 720, 11, "Secret") }], {
  info: { Title: "Hidden" },
  encrypt: { user: "user", owner: "owner" },
});

test("openDocument, countPages, isPDF", () => {
  const doc = Document.openDocument(SAMPLE);
  assert.ok(doc instanceof Document);
  assert.equal(doc.countPages(), 3);
  assert.equal(doc.isPDF(), true);
  assert.equal(Document.openDocument(SAMPLE.buffer, "application/pdf").countPages(), 3);
  assert.equal(Document.openDocument(SAMPLE, "pdf").countPages(), 3);
  assert.throws(() => Document.openDocument(SAMPLE, "application/epub+zip"), /PDF documents only/);
  assert.throws(() => Document.openDocument(new Uint8Array()), /Cannot open empty stream\./);
});

test("getMetaData", () => {
  const doc = Document.openDocument(SAMPLE);
  assert.equal(doc.getMetaData("format"), "PDF 1.7");
  assert.equal(doc.getMetaData("info:Title"), "Generated");
  assert.equal(doc.getMetaData("info:Author"), "Tests");
  assert.equal(doc.getMetaData("info:CreationDate"), "D:20240102030405+05'30'");
  assert.equal(doc.getMetaData("info:Subject"), undefined);
  assert.equal(doc.getMetaData("encryption"), undefined);
  assert.equal(doc.getMetaData("no-such-key"), undefined);
});

test("loadOutline nests by level", () => {
  const outline = Document.openDocument(SAMPLE).loadOutline();
  assert.deepEqual(outline, [
    { title: "Title Here", uri: undefined, open: false, page: 0, down: [{ title: "Child", uri: undefined, open: false, page: 1 }] },
    { title: "Third", uri: undefined, open: false, page: 2 },
  ]);
  assert.equal(Document.openDocument(build([{ content: "" }])).loadOutline(), null);
});

test("passwords", () => {
  const plain = Document.openDocument(SAMPLE);
  assert.equal(plain.needsPassword(), false);
  assert.equal(plain.authenticatePassword("x"), 1);
  const doc = Document.openDocument(LOCKED);
  assert.equal(doc.needsPassword(), true);
  assert.equal(doc.getMetaData("info:Title"), undefined);
  assert.throws(() => doc.loadPage(0), /document closed or encrypted/);
  assert.equal(doc.authenticatePassword("wrong"), 0);
  assert.equal(doc.authenticatePassword("owner"), 4);
  assert.equal(doc.getMetaData("info:Title"), "Hidden");
  assert.equal(doc.getMetaData("encryption"), "Standard V1 R2 40-bit RC4");
  assert.equal(doc.loadPage(0).toStructuredText().asText(), "Secret\n");
  assert.equal(Document.openDocument(LOCKED).authenticatePassword("user"), 2);
});

test("loadPage and getBounds", () => {
  const doc = Document.openDocument(SAMPLE);
  assert.ok(doc.loadPage(0) instanceof Page);
  assert.deepEqual(doc.loadPage(0).getBounds(), [0, 0, 612, 792]);
  assert.deepEqual(doc.loadPage(1).getBounds(), [0, 0, 400, 600]);
  assert.deepEqual(doc.loadPage(1).getBounds("MediaBox"), [0, 0, 612, 792]);
  assert.deepEqual(doc.loadPage(2).getBounds(), [0, 0, 842, 595]);
  assert.throws(() => doc.loadPage(1).getBounds("BleedBox"), /unsupported page box: BleedBox/);
  assert.throws(() => doc.loadPage(3), /page not in document/);
  assert.throws(() => doc.loadPage(-1), /page not in document/);
});

test("toStructuredText().asText() with option strings", () => {
  const doc = Document.openDocument(SAMPLE);
  const st = doc.loadPage(0).toStructuredText("preserve-whitespace");
  assert.ok(st instanceof StructuredText);
  assert.equal(st.asText(), "Title Here\nBody text line one.\n");
  const page = doc.loadPage(1);
  assert.equal(page.toStructuredText().asText(), "English-\nto-German\n");
  assert.equal(page.toStructuredText("dehyphenate").asText(), "Englishto-German\n");
  assert.equal(page.toStructuredText("dehyphenate=yes,preserve-ligatures=off").asText(), "Englishto-German\n");
  assert.equal(page.toStructuredText("dehyphenate='no'").asText(), "English-\nto-German\n");
  assert.equal(doc.loadPage(0).toStructuredText("clip-rect=0:0:300:70").asText(), "Title Here\n");
  assert.throws(() => page.toStructuredText("preserve-everything"), /unknown structured-text option: preserve-everything/);
  assert.throws(() => page.toStructuredText("dehyphenate=maybe"), /not a boolean/);
  assert.throws(() => page.toStructuredText("clip-rect=1:2"), /x0:y0:x1:y1/);
});

test("asJSON follows MuPDF.js's documented shape", () => {
  const json = JSON.parse(Document.openDocument(SAMPLE).loadPage(0).toStructuredText().asJSON());
  assert.deepEqual(Object.keys(json), ["blocks"]);
  const block = json.blocks[0];
  assert.deepEqual(Object.keys(block), ["type", "bbox", "lines"]);
  assert.equal(block.type, "text");
  assert.deepEqual(Object.keys(block.bbox), ["x", "y", "w", "h"]);
  const line = block.lines[0];
  assert.deepEqual(Object.keys(line), ["wmode", "bbox", "font", "x", "y", "text"]);
  assert.deepEqual(line.font, { name: "Helvetica-Bold", family: "sans-serif", weight: "bold", style: "normal", size: 24 });
  assert.equal(line.text, "Title Here");
  assert.deepEqual([line.x, line.y], [72, 72]);
  const scaled = JSON.parse(Document.openDocument(SAMPLE).loadPage(0).toStructuredText().asJSON(2));
  assert.deepEqual([scaled.blocks[0].lines[0].x, scaled.blocks[0].lines[0].font.size], [144, 48]);
});

test("Document.toMarkdown reuses the open document", () => {
  const doc = Document.openDocument(SAMPLE);
  const { toMarkdown } = require("../pkg");
  assert.equal(doc.toMarkdown({ pages: [0] }), toMarkdown(SAMPLE, { pages: [0] }));
  assert.throws(() => doc.toMarkdown({ nope: 1 }), /unknown option\(s\): nope/);
});
