// Generates the leafmark mark: a page (leaf) with a folded corner whose text lines run out of
// the page and end in a downward chevron, Markdown's arrow out of the PDF. Colours come from
// assets/palette.json (SSOT).
// Usage: node scripts/brand-mark.mjs   (writes assets/mark.svg and assets/mark-ondark.svg)
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const ASSETS = new URL('../assets/', import.meta.url);
const PAGE = { x: 10, y: 6, w: 34, h: 46, fold: 11, r: 3 };
const LINES = [
  { y: 21, x1: 17, x2: 37 },
  { y: 29, x1: 17, x2: 44 },
  { y: 37, x1: 17, x2: 52 },
];
const STROKE = 4.5;

function pagePath({ x, y, w, h, fold, r }) {
  const right = x + w;
  const bottom = y + h;
  return [
    `M${x + r} ${y}`,
    `H${right - fold}`,
    `L${right} ${y + fold}`,
    `V${bottom - r}`,
    `Q${right} ${bottom} ${right - r} ${bottom}`,
    `H${x + r}`,
    `Q${x} ${bottom} ${x} ${bottom - r}`,
    `V${y + r}`,
    `Q${x} ${y} ${x + r} ${y}`,
    'Z',
  ].join(' ');
}

export function markBody(colors) {
  const { x, y, w, fold } = PAGE;
  const foldPath = `M${x + w - fold} ${y} V${y + fold} H${x + w} Z`;
  const lines = LINES.map(
    (l) => `<line x1="${l.x1}" y1="${l.y}" x2="${l.x2}" y2="${l.y}" stroke="${colors.line}" stroke-width="${STROKE}" stroke-linecap="round"/>`,
  );
  const last = LINES[LINES.length - 1];
  const chevron = `<path d="M${last.x2 - 7} ${last.y + 7} L${last.x2} ${last.y + 14} L${last.x2 + 7} ${last.y + 7}" fill="none" stroke="${colors.line}" stroke-width="${STROKE}" stroke-linecap="round" stroke-linejoin="round"/>`;
  const stem = `<line x1="${last.x2}" y1="${last.y}" x2="${last.x2}" y2="${last.y + 13}" stroke="${colors.line}" stroke-width="${STROKE}" stroke-linecap="round"/>`;
  return [
    `<path d="${pagePath(PAGE)}" fill="${colors.page}" fill-opacity="0.28" stroke="${colors.page}" stroke-width="3" stroke-linejoin="round"/>`,
    `<path d="${foldPath}" fill="${colors.page}" stroke="${colors.page}" stroke-width="2" stroke-linejoin="round"/>`,
    ...lines,
    stem,
    chevron,
  ].join('\n  ');
}

export function loadPalette() {
  return JSON.parse(readFileSync(new URL('palette.json', ASSETS), 'utf8'));
}

function markSvg(colors, name) {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64" role="img" aria-label="${name}">
  <title>${name}</title>
  ${markBody(colors)}
</svg>
`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const p = loadPalette();
  writeFileSync(new URL('mark.svg', ASSETS), markSvg(p.mark.light, p.name));
  writeFileSync(new URL('mark-ondark.svg', ASSETS), markSvg(p.mark.dark, p.name));
  console.log('wrote assets/mark.svg, assets/mark-ondark.svg');
}
