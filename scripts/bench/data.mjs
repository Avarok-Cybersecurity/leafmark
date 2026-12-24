// Loads benchmark JSON lines (bench/run.py) and reduces them to cells. The single source for the
// README tables, the charts and every number quoted elsewhere.
import { readFileSync } from 'node:fs';

export function loadRecords(file) {
  const records = readFileSync(file, 'utf8')
    .split('\n')
    .filter((line) => line.trim() !== '')
    .map((line) => JSON.parse(line));
  if (records.length === 0) throw new Error(`${file} has no records`);
  const m = (r) => `${r.machine.cpu}, ${r.machine.cores} cores, ${r.machine.ram_gb} GB, ${r.machine.os}, Python ${r.machine.python}, ${r.machine.rustc}`;
  const machines = new Set(records.map(m));
  if (machines.size !== 1) throw new Error(`${file} mixes machines: ${[...machines].join(' | ')}`);
  const loads = records.map((r) => r.load_before);
  return { records, machine: [...machines][0], load: [Math.min(...loads), Math.max(...loads)] };
}

/** The record of one cell, or null if unmeasured. */
export function record(records, { pkg, workload, doc, threads }) {
  const hits = records.filter((r) => r.package === pkg && r.workload === workload && r.doc === doc && r.threads === threads);
  if (hits.length > 1) throw new Error(`duplicate cell ${pkg}/${workload}/${doc}/${threads}`);
  return hits.length === 1 ? hits[0] : null;
}

/** Median seconds of one cell, or null. */
export const seconds = (records, key) => record(records, key)?.median_s ?? null;

/** The version recorded for a package (one per file). */
export function version(records, pkg) {
  const v = new Set(records.filter((r) => r.package === pkg).map((r) => r.version));
  if (v.size !== 1) throw new Error(`${pkg}: ${v.size} versions recorded`);
  return [...v][0];
}

export const fmtS = (v) => (v === null ? '–' : v >= 10 ? `${v.toFixed(1)} s` : v >= 1 ? `${v.toFixed(2)} s` : `${(v * 1000).toFixed(v >= 0.1 ? 0 : 1)} ms`);
export const fmtRatio = (ours, theirs) => (ours === null || theirs === null ? '–' : `${(theirs / ours).toFixed(theirs / ours >= 10 ? 0 : 1)}×`);
export const fmtFid = (v) => (v === undefined || v === null ? '–' : v.toFixed(3));
