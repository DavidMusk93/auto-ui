#!/usr/bin/env node
// Apples-to-apples benchmark for Auto-UI pure-code Heuristic-Learning policies.
// Usage: node train/bench-policies.mjs [--check]
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { performance } from 'node:perf_hooks';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const CHECK = process.argv.includes('--check');

async function loadBuilt() {
  try {
    const core = await import(join(root, 'dist', 'auto-ui-core.js'));
    const corpus = await import(join(root, 'train', 'corpus.mjs'));
    return { core, corpus };
  } catch (error) {
    console.error('missing dist build; run "npm run build" first');
    throw error;
  }
}

function macroF1(preds, labels) {
  const classes = [...new Set([...preds, ...labels])];
  let sum = 0;
  for (const c of classes) {
    let tp = 0, fp = 0, fn = 0;
    for (let i = 0; i < labels.length; i++) {
      if (preds[i] === c && labels[i] === c) tp++;
      else if (preds[i] === c && labels[i] !== c) fp++;
      else if (preds[i] !== c && labels[i] === c) fn++;
    }
    const p = tp + fp ? tp / (tp + fp) : 0;
    const r = tp + fn ? tp / (tp + fn) : 0;
    sum += p + r ? (2 * p * r) / (p + r) : 0;
  }
  return sum / Math.max(1, classes.length);
}

function evaluate(name, samples, classify) {
  const t0 = performance.now();
  const preds = samples.map((sample) => classify(sample.text));
  const ms = performance.now() - t0;
  const labels = samples.map((sample) => sample.label);
  let correct = 0;
  const misses = [];
  for (let i = 0; i < samples.length; i++) {
    if (preds[i] === labels[i]) correct++;
    else if (misses.length < 8) misses.push({ expected: labels[i], got: preds[i], family: samples[i].family });
  }
  return {
    name,
    n: samples.length,
    accuracy: Number((correct / samples.length).toFixed(4)),
    macroF1: Number(macroF1(preds, labels).toFixed(4)),
    usPerSample: Number(((ms * 1000) / samples.length).toFixed(1)),
    misses,
  };
}

const { core, corpus } = await loadBuilt();
const blockHoldout = corpus.generateCorpus({ seed: 20261226, trainPerFamily: 24, holdoutPerFamily: 16 }).holdout;
const langHoldout = corpus.generateLangCorpus({ seed: 20261227, trainPerFamily: 24, holdoutPerFamily: 16 }).holdout;
const linkHoldout = corpus.generateLinkCorpus({ seed: 20261228, trainPerFamily: 12, holdoutPerFamily: 10 }).holdout;
const linkLayoutHoldout = corpus.generateLinkLayoutCorpus({ seed: 20261229, trainPerFamily: 16, holdoutPerFamily: 12 }).holdout;
const tableLayoutHoldout = corpus.generateTableLayoutCorpus({ seed: 20261230, trainPerFamily: 12, holdoutPerFamily: 8 }).holdout;
const presentationHoldout = corpus.generatePresentationCorpus({ seed: 20261231, trainPerFamily: 12, holdoutPerFamily: 8 }).holdout;
const block = evaluate('auto-ui-block', blockHoldout, (text) => core.classifyAutoUiBlock(text).label);
const lang = evaluate('auto-ui-lang', langHoldout, (text) => core.classifyCodeLanguage(text).lang);
const link = evaluate('auto-ui-link', linkHoldout, (text) => core.classifyLinkPermission(text).label);
const linkLayout = evaluate('auto-ui-link-layout', linkLayoutHoldout, (text) => core.classifyLinkLayout(text).label);
const tableLayout = evaluate('auto-ui-table-layout', tableLayoutHoldout, (text) => core.classifyTableLayout(text).label);
const presentation = evaluate('auto-ui-presentation', presentationHoldout, (text) => core.classifyPresentation(text).label);
const correctionPath = join(root, 'train', 'data', 'ui-corrections.jsonl');
const correctionRows = readFileSync(correctionPath, 'utf8').trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
const correctionResults = correctionRows.map((row) => {
  let got;
  if (row.kind === 'link_layout') got = core.classifyLinkLayout(row.input).label;
  else if (row.kind === 'link_permission') got = core.classifyLinkPermission(row.input).label;
  else if (row.kind === 'title_policy') got = core.conciseTitle(row.input);
  else if (row.kind === 'progress_stage') got = core.classifyProgressStage(row.input).label;
  else if (row.kind === 'table_layout') got = core.classifyTableLayout(row.input).label;
  else if (row.kind === 'block_layout') got = core.classifyAutoUiBlock(row.input).label;
  else if (row.kind === 'summary') got = core.summaryFromMarkdown(row.input);
  else if (row.kind === 'list_layout') got = core.classifyListLayout(row.input).label;
  else if (row.kind === 'presentation') got = core.classifyPresentation(row.input).label;
  else throw new Error(`unknown ui correction kind: ${row.kind}`);
  return { kind: row.kind, input: row.input, expected: row.label, got, ok: got === row.label };
});
const uiCorrections = {
  n: correctionResults.length,
  passed: correctionResults.filter((row) => row.ok).length,
  accuracy: correctionResults.length ? correctionResults.filter((row) => row.ok).length / correctionResults.length : 1,
  misses: correctionResults.filter((row) => !row.ok),
};
const policyBytes = readFileSync(join(root, 'auto-ui-policies.ts')).length;
const blockBytes = readFileSync(join(root, 'models', 'auto-ui-model.json')).length;
const langBytes = readFileSync(join(root, 'models', 'auto-ui-lang-model.json')).length;
const result = {
  schema_version: 1,
  mode: 'pure-code',
  policySourceBytes: policyBytes,
  legacyModelBytes: { block: blockBytes, lang: langBytes },
  block,
  lang,
  link,
  linkLayout,
  tableLayout,
  presentation,
  uiCorrections,
  gates: {
    blockHoldoutAccuracy: block.accuracy >= 0.99,
    blockHoldoutMacroF1: block.macroF1 >= 0.98,
    langHoldoutAccuracy: lang.accuracy >= 0.99,
    langHoldoutMacroF1: lang.macroF1 >= 0.98,
    linkHoldoutAccuracy: link.accuracy >= 0.99,
    linkHoldoutMacroF1: link.macroF1 >= 0.98,
    linkLayoutHoldoutAccuracy: linkLayout.accuracy >= 0.99,
    linkLayoutHoldoutMacroF1: linkLayout.macroF1 >= 0.98,
    tableLayoutHoldoutAccuracy: tableLayout.accuracy >= 0.99,
    tableLayoutHoldoutMacroF1: tableLayout.macroF1 >= 0.98,
    presentationHoldoutAccuracy: presentation.accuracy >= 0.99,
    presentationHoldoutMacroF1: presentation.macroF1 >= 0.98,
    uiCorrectionsGate: uiCorrections.accuracy >= 1,
  },
};
if (CHECK) {
  const ok = Object.values(result.gates).every(Boolean);
  console.log(JSON.stringify(result, null, 2));
  if (!ok) {
    console.error('policy benchmark gate failed');
    process.exit(1);
  }
  console.log('auto-ui policy benchmark: gates pass');
} else {
  console.log(JSON.stringify(result, null, 2));
}
