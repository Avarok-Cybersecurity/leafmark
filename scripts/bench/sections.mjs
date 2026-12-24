// The fidelity table and the summary ratios, derived from the same JSON lines as the charts.
import { record, seconds, fmtFid } from './data.mjs';

const FIELDS = [
  ['char_similarity', 'characters'], ['reading_order', 'reading order'], ['headings_p', 'headings P'],
  ['headings_r', 'headings R'], ['lists_p', 'lists P'], ['lists_r', 'lists R'], ['table_cells_f1', 'table cells F1'],
];
const COMPARED = [['leafmark', 1, 'leafmark'], ['pymupdf4llm', 1, 'pymupdf4llm default'], ['pdf_oxide', 1, 'pdf_oxide']];

function fid(records, pkg, threads, doc) {
  return record(records, { pkg, workload: 'to_markdown', doc, threads })?.fidelity_vs_classic ?? null;
}

function mean(xs) {
  const v = xs.filter((x) => typeof x === 'number');
  return v.length === 0 ? null : v.reduce((a, b) => a + b, 0) / v.length;
}

/** Markdown fidelity against pymupdf4llm's classic engine, corpus means, for each contender. */
export function fidelitySection(records, config) {
  const head = `| Markdown compared with pymupdf4llm classic | ${FIELDS.map(([, l]) => l).join(' | ')} |`;
  const rule = `|---|${FIELDS.map(() => '---:').join('|')}|`;
  const rows = COMPARED.map(([pkg, t, label]) => {
    const per = config.docs.map((d) => fid(records, pkg, t, d)).filter((x) => x !== null);
    return `| ${label} | ${FIELDS.map(([k]) => fmtFid(mean(per.map((p) => p[k])))).join(' | ')} |`;
  });
  return ['### Fidelity', '',
    'Speed means nothing without the same output. Each row is the mean over the corpus of [bench/scripts/fidelity.py](bench/scripts/fidelity.py) run on that package\'s Markdown against pymupdf4llm\'s classic engine (1.000 is identical). pymupdf4llm\'s own default (layout) engine is in the table for scale: the two engines that ship in pymupdf4llm differ from each other more than leafmark differs from the classic one.', '',
    head, rule, ...rows].join('\n');
}

/** Headline ratios: the other package's seconds over leafmark's, per document, min and max. */
export function summaryRatios(records, config, all) {
  const { workload, theirs } = config.headline;
  const ratios = (threads) => config.docs
    .map((doc) => {
      const ours = seconds(records, { pkg: 'leafmark', workload, doc, threads });
      const ref = seconds(records, { pkg: theirs, workload, doc, threads: 1 });
      return ours && ref ? ref / ours : null;
    })
    .filter((x) => x !== null);
  const range = (xs) => ({ min: Number(Math.min(...xs).toFixed(1)), max: Number(Math.max(...xs).toFixed(1)) });
  const total = (pkg, threads) => config.docs.reduce((s, doc) => s + (seconds(records, { pkg, workload, doc, threads }) ?? 0), 0);
  return {
    headline: { workload, versus: theirs, one_thread: range(ratios(1)), all_threads: range(ratios(all)), threads: all },
    corpus_seconds: { leafmark_1: Number(total('leafmark', 1).toFixed(2)), [`leafmark_${all}`]: Number(total('leafmark', all).toFixed(2)), [theirs]: Number(total(theirs, 1).toFixed(1)) },
  };
}
