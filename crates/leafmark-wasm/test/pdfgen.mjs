// Tiny PDF writer for the tests (mirror of crates/leafmark-py/tests/pdfgen.py): uncompressed pages
// with standard-14 text, ruled tables, an outline, an Info dictionary and RC4-40 encryption.
import { createHash } from "node:crypto";

const FONTS = { F1: "Helvetica", F2: "Helvetica-Bold", F3: "Courier" };
const PAD = Buffer.from("28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A", "hex");
const md5 = (...parts) => createHash("md5").update(Buffer.concat(parts)).digest();

const esc = (s) => s.replace(/[\\()]/g, (c) => "\\" + c);
export const text = (x, y, size, s, font = "F1") => `BT /${font} ${size} Tf ${x} ${y} Td (${esc(s)}) Tj ET\n`;

export function grid(x0, y0, colW, rowH, cols, rows) {
  let out = "0.5 w\n";
  for (let r = 0; r <= rows; r++) out += `${x0} ${y0 - r * rowH} m ${x0 + cols * colW} ${y0 - r * rowH} l S\n`;
  for (let c = 0; c <= cols; c++) out += `${x0 + c * colW} ${y0} m ${x0 + c * colW} ${y0 - rows * rowH} l S\n`;
  return out;
}

export function rc4(key, data) {
  const s = Array.from({ length: 256 }, (_, i) => i);
  for (let i = 0, j = 0; i < 256; i++) {
    j = (j + s[i] + key[i % key.length]) & 255;
    [s[i], s[j]] = [s[j], s[i]];
  }
  const out = Buffer.alloc(data.length);
  for (let n = 0, i = 0, j = 0; n < data.length; n++) {
    i = (i + 1) & 255;
    j = (j + s[i]) & 255;
    [s[i], s[j]] = [s[j], s[i]];
    out[n] = data[n] ^ s[(s[i] + s[j]) & 255];
  }
  return out;
}

const pad = (pw) => Buffer.concat([Buffer.from(pw, "latin1"), PAD]).subarray(0, 32);

/** pages: [{content, mediabox?, cropbox?, rotate?}]; outline: [[level, title, pageIndex]]. */
export function build(pages, { info, outline = [], encrypt } = {}) {
  const fileId = md5(Buffer.from(JSON.stringify([pages, info, outline])));
  let key = null;
  let encBody = null;
  if (encrypt) {
    const o = rc4(md5(pad(encrypt.owner)).subarray(0, 5), pad(encrypt.user));
    const p = Buffer.alloc(4);
    p.writeInt32LE(-4);
    key = md5(pad(encrypt.user), o, p, fileId).subarray(0, 5);
    encBody = `<< /Filter /Standard /V 1 /R 2 /Length 40 /P -4 /O <${o.toString("hex")}> /U <${rc4(key, PAD).toString("hex")}> >>`;
  }
  const objs = [];
  const reserve = () => objs.push("") && objs.length;
  const crypt = (num, data) => {
    if (!key) return data;
    const k = md5(key, Buffer.from([num & 255, (num >> 8) & 255, num >> 16, 0, 0]));
    return rc4(k.subarray(0, 10), data);
  };
  const str = (num, s) => `<${crypt(num, Buffer.from(s, "latin1")).toString("hex")}>`;
  const stream = (num, data) => {
    const enc = crypt(num, Buffer.from(data, "latin1"));
    objs[num - 1] = Buffer.concat([Buffer.from(`<< /Length ${enc.length} >>\nstream\n`), enc, Buffer.from("\nendstream")]);
  };
  const catalog = reserve();
  const pagesNum = reserve();
  const fontNums = Object.keys(FONTS).map((name) => {
    const n = reserve();
    objs[n - 1] = `<< /Type /Font /Subtype /Type1 /BaseFont /${FONTS[name]} /Encoding /WinAnsiEncoding >>`;
    return `/${name} ${n} 0 R`;
  });
  const pageNums = pages.map(() => reserve());
  pages.forEach((p, i) => {
    const content = reserve();
    stream(content, p.content ?? "");
    let extra = p.rotate ? ` /Rotate ${p.rotate}` : "";
    if (p.cropbox) extra += ` /CropBox [${p.cropbox.join(" ")}]`;
    const mb = (p.mediabox ?? [0, 0, 612, 792]).join(" ");
    objs[pageNums[i] - 1] = `<< /Type /Page /Parent ${pagesNum} 0 R /MediaBox [${mb}]${extra} /Resources << /Font << ${fontNums.join(" ")} >> >> /Contents ${content} 0 R >>`;
  });
  objs[pagesNum - 1] = `<< /Type /Pages /Kids [${pageNums.map((n) => `${n} 0 R`).join(" ")}] /Count ${pages.length} >>`;
  let catExtra = "";
  if (outline.length) {
    const root = reserve();
    const nums = outline.map(() => reserve());
    const parents = [];
    const stack = [];
    outline.forEach(([lvl], i) => {
      while (stack.length && outline[stack.at(-1)][0] >= lvl) stack.pop();
      parents.push(stack.length ? stack.at(-1) : null);
      stack.push(i);
    });
    outline.forEach(([, title, page], i) => {
      const sibs = outline.map((_, k) => k).filter((k) => parents[k] === parents[i]);
      const kids = outline.map((_, k) => k).filter((k) => parents[k] === i);
      const pos = sibs.indexOf(i);
      let d = `<< /Title ${str(nums[i], title)} /Parent ${parents[i] === null ? root : nums[parents[i]]} 0 R`;
      if (pos > 0) d += ` /Prev ${nums[sibs[pos - 1]]} 0 R`;
      if (pos + 1 < sibs.length) d += ` /Next ${nums[sibs[pos + 1]]} 0 R`;
      if (kids.length) d += ` /First ${nums[kids[0]]} 0 R /Last ${nums[kids.at(-1)]} 0 R /Count ${kids.length}`;
      objs[nums[i] - 1] = d + ` /Dest [${pageNums[page]} 0 R /XYZ 0 792 0] >>`;
    });
    const top = outline.map((_, k) => k).filter((k) => parents[k] === null);
    objs[root - 1] = `<< /Type /Outlines /First ${nums[top[0]]} 0 R /Last ${nums[top.at(-1)]} 0 R /Count ${top.length} >>`;
    catExtra = ` /Outlines ${root} 0 R`;
  }
  objs[catalog - 1] = `<< /Type /Catalog /Pages ${pagesNum} 0 R${catExtra} >>`;
  let trailerExtra = "";
  if (info) {
    const n = reserve();
    objs[n - 1] = "<< " + Object.entries(info).map(([k, v]) => `/${k} ${str(n, v)}`).join(" ") + " >>";
    trailerExtra += ` /Info ${n} 0 R`;
  }
  if (encBody) {
    const n = reserve();
    objs[n - 1] = encBody;
    trailerExtra += ` /Encrypt ${n} 0 R`;
  }
  const parts = [Buffer.from("%PDF-1.7\n")];
  let len = parts[0].length;
  const offsets = [];
  objs.forEach((body, i) => {
    offsets.push(len);
    const b = Buffer.concat([Buffer.from(`${i + 1} 0 obj\n`), typeof body === "string" ? Buffer.from(body, "latin1") : body, Buffer.from("\nendobj\n")]);
    parts.push(b);
    len += b.length;
  });
  let xref = `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n`;
  xref += offsets.map((o) => `${String(o).padStart(10, "0")} 00000 n \n`).join("");
  const id = fileId.toString("hex");
  xref += `trailer\n<< /Size ${objs.length + 1} /Root ${catalog} 0 R${trailerExtra} /ID [<${id}> <${id}>] >>\nstartxref\n${len}\n%%EOF\n`;
  parts.push(Buffer.from(xref));
  return new Uint8Array(Buffer.concat(parts));
}
