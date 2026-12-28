#!/usr/bin/env node
// Pack labeled text blocks into the anonymized feature-row format consumed by
// train/train.mjs. Raw text is never written to the output; only quantized
// feature vectors, labels and split metadata are kept.
//
// Usage:
//   node train/pack-features.mjs --input labeled.jsonl --output my-features.jsonl.gz
//
// Input rows (JSONL):
//   {"text":"| a | b |\n| --- | --- |\n| 1 | 2 |","label":"table","kind":"b","split":"train"}
//   {"text":"fn main() {}","label":"rust","kind":"l","split":"holdout","source":"m"}
// kind: b = block model (12 labels), l = code-language model (11 labels).
// split: train (h=0) or holdout (h=1). source: r/m/n (default r).

import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { gzipSync } from 'node:zlib';

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = join(here, '..');

function arg(name, fallback) {
  const i = process.argv.indexOf(name);
  return i >= 0 && process.argv[i + 1] ? process.argv[i + 1] : fallback;
}

const input = arg('--input', '');
const output = arg('--output', '');
const featuresPath = resolve(arg('--features', join(repoRoot, 'dist', 'auto-ui-features.js')));
if (!input || !output) {
  console.error('usage: node train/pack-features.mjs --input labeled.jsonl --output out.jsonl[.gz]');
  process.exit(2);
}
const mod = await import(pathToFileURL(featuresPath).href);
const { extractAutoUiFeatures, AUTO_UI_LABELS, AUTO_UI_CODE_LANGS } = mod;
const blockLabels = new Set(AUTO_UI_LABELS);
const langLabels = new Set(AUTO_UI_CODE_LANGS);

const lines = readFileSync(resolve(input), 'utf8').split('\n').filter((line) => line.trim());
const out = [];
const counts = { b: 0, l: 0, holdout: 0 };
for (let i = 0; i < lines.length; i++) {
  let row;
  try {
    row = JSON.parse(lines[i]);
  } catch (err) {
    console.error(`line ${i + 1}: invalid JSON: ${err.message}`);
    process.exit(2);
  }
  if (typeof row.text !== 'string' || !row.text.trim()) {
    console.error(`line ${i + 1}: missing text`);
    process.exit(2);
  }
  const kind = row.kind === 'l' ? 'l' : 'b';
  const label = String(row.label || '');
  const valid = kind === 'b' ? blockLabels.has(label) : langLabels.has(label);
  if (!valid) {
    console.error(`line ${i + 1}: label "${label}" is not valid for kind ${kind}`);
    process.exit(2);
  }
  const source = ['r', 'm', 'n'].includes(row.source) ? row.source : 'r';
  const holdout = row.split === 'holdout' || row.holdout === true ? 1 : 0;
  const bytes = Uint8Array.from(extractAutoUiFeatures(row.text));
  if (bytes.length !== mod.AUTO_UI_FEATURES.length) {
    console.error(`line ${i + 1}: feature length ${bytes.length} != ${mod.AUTO_UI_FEATURES.length}`);
    process.exit(2);
  }
  out.push(JSON.stringify({
    k: kind,
    h: holdout,
    s: source,
    y: label,
    x: Buffer.from(bytes).toString('base64'),
  }));
  counts[kind]++;
  if (holdout) counts.holdout++;
}
const payload = out.join('\n') + '\n';
const target = resolve(output);
mkdirSync(dirname(target), { recursive: true });
writeFileSync(target, target.endsWith('.gz') ? gzipSync(Buffer.from(payload)) : payload);
const sha256 = createHash('sha256').update(readFileSync(target)).digest('hex').slice(0, 16);
console.log(`packed ${out.length} rows (block=${counts.b} lang=${counts.l} holdout=${counts.holdout}) -> ${target} sha256=${sha256}`);
