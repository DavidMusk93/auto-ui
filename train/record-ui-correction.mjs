#!/usr/bin/env node
// Record one UI correction into the Auto-UI regression corpus.
// Usage: node train/record-ui-correction.mjs \
//   --kind link_layout|link_permission --input "..." --label inline --note "why"
import { appendFileSync, existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const argv = process.argv.slice(2);
const arg = (name) => {
  const i = argv.indexOf(name);
  return i >= 0 && argv[i + 1] ? argv[i + 1] : '';
};
const kind = arg('--kind');
const input = arg('--input');
const label = arg('--label');
const note = arg('--note');
const allowed = {
  link_layout: ['inline_compact', 'standalone'],
  link_permission: ['public', 'restricted'],
  progress_stage: ['research', 'modify', 'verify', 'other'],
  table_layout: ['kv_rows', 'native_table', 'row_cards', 'fallback_markdown'],
  presentation: ['lead', 'risk', 'benefit', 'metric', 'verification', 'action', 'detail'],
};
// title_policy labels are free-form expected concise titles (<=24 CJK chars).
if ((!allowed[kind] && kind !== 'title_policy') || !input || !label || (allowed[kind] && !allowed[kind].includes(label))) {
  console.error('usage: record-ui-correction.mjs --kind link_layout|link_permission|title_policy|progress_stage|table_layout|presentation --input TEXT --label LABEL [--note TEXT]');
  process.exit(2);
}
const file = join(root, 'train', 'data', 'ui-corrections.jsonl');
const row = { kind, input, label, ...(note ? { note } : {}) };
if (existsSync(file)) {
  for (const line of readFileSync(file, 'utf8').split('\n')) {
    if (line.trim() && JSON.parse(line).input === input && JSON.parse(line).kind === kind) {
      console.error('correction already recorded for this input');
      process.exit(1);
    }
  }
}
appendFileSync(file, JSON.stringify(row) + '\n');
console.log(`recorded ${kind} correction; run "npm run check" to gate it`);
