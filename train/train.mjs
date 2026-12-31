#!/usr/bin/env node
// Auto-UI offline training pipeline (Heuristic Learning, no gradient descent).
//
//   synthetic corpus (corpus.mjs)  +  anonymized real feature rows
//   (train/data/real-features.jsonl.gz or --real custom.jsonl[.gz])
//                     |
//                     v
//   113 quantized integer features (auto-ui-features.ts)
//                     |
//                     +-- explicit heuristic scoring rules (hand-authored code)
//                     +-- closed-form ridge regression (normal equations, no gradients)
//                     v
//   heuristic-ridge model artifacts (weights + explicit rules) + metrics
//
// Usage:
//   node train/train.mjs                         # regenerate artifacts + metrics
//   node train/train.mjs --check                 # verify committed artifacts/gates
//   node train/train.mjs --real custom.jsonl.gz --out-dir custom-out
//
// Requires `npm run build` first (imports dist/auto-ui-features.js by default).

import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { gunzipSync } from 'node:zlib';
import { generateCorpus, generateLangCorpus } from './corpus.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = join(here, '..');

function arg(name, fallback) {
  const i = process.argv.indexOf(name);
  return i >= 0 && process.argv[i + 1] ? process.argv[i + 1] : fallback;
}

const CHECK = process.argv.includes('--check');
const DIST_FEATURES = resolve(arg('--features', join(repoRoot, 'dist', 'auto-ui-features.js')));
const OUT_DIR = resolve(arg('--out-dir', repoRoot));
if (!existsSync(DIST_FEATURES)) {
  console.error(`missing ${DIST_FEATURES}: run "npm run build" first`);
  process.exit(2);
}
const featuresMod = await import(pathToFileURL(DIST_FEATURES).href);
const {
  extractAutoUiFeatures,
  AUTO_UI_LABELS,
  AUTO_UI_FEATURES,
  AUTO_UI_CODE_LANGS,
  AUTO_UI_WORD_HASH_START,
} = featuresMod;
const K = AUTO_UI_LABELS.length;
const LK = AUTO_UI_CODE_LANGS.length;
const F = AUTO_UI_FEATURES.length;
const FEATURE_INDEX = Object.fromEntries(AUTO_UI_FEATURES.map((name, index) => [name, index]));

const MODEL_PATH = join(OUT_DIR, 'auto-ui-model.ts');
const LANG_MODEL_PATH = join(OUT_DIR, 'auto-ui-lang-model.ts');
const JSON_MODEL_PATH = join(OUT_DIR, 'models', 'auto-ui-model.json');
const JSON_LANG_MODEL_PATH = join(OUT_DIR, 'models', 'auto-ui-lang-model.json');
const METRICS_PATH = join(OUT_DIR, 'train', 'metrics.json');
const BASELINE_METRICS_PATH = join(here, 'metrics-gbdt-baseline.json');
const REAL_FEATURES_PATH = resolve(arg('--real', join(here, 'data', 'real-features.jsonl.gz')));

const round = (value, digits = 6) => {
  const scale = 10 ** digits;
  return Math.round(value * scale) / scale;
};
const round4 = (v) => Math.round(v * 10000) / 10000;

function decodeFeatures(b64) {
  return Array.from(Buffer.from(b64, 'base64'));
}

function loadRealFeatures() {
  if (!existsSync(REAL_FEATURES_PATH)) return { rows: [], sha: '' };
  const raw = readFileSync(REAL_FEATURES_PATH);
  const text = REAL_FEATURES_PATH.endsWith('.gz') ? gunzipSync(raw).toString('utf8') : raw.toString('utf8');
  const rows = [];
  for (const line of text.split('\n')) {
    if (!line.trim()) continue;
    const row = JSON.parse(line);
    const x = decodeFeatures(row.x);
    if (x.length !== F) throw new Error(`real feature row length ${x.length} != ${F}`);
    rows.push({ ...row, x });
  }
  const sha = createHash('sha256').update(raw).digest('hex').slice(0, 16);
  return { rows, sha };
}

function capByLabel(rows, cap) {
  const counts = new Map();
  const out = [];
  for (const row of rows) {
    const key = `${row.k}:${row.s}:${row.y}`;
    const c = counts.get(key) || 0;
    if (c >= cap) continue;
    counts.set(key, c + 1);
    out.push(row);
  }
  return out;
}

/* ------------------------ explicit heuristic rules ------------------------ */

function labelAdds(labels, parts) {
  return labels.map((label) => parts[label] || 0);
}

function featureCond(name, op, v) {
  const f = FEATURE_INDEX[name];
  if (f === undefined) throw new Error(`unknown auto-ui feature: ${name}`);
  return { f, op, v };
}

function heuristicBlockRules() {
  return [
    // Pipe-columns without a table separator, JSON shape or box/arrow cues read as prose (not diagram/code/kv).
    {
      when: [
        featureCond('json_array_shape', '>=', 180),
        featureCond('json_shape', '<=', 10),
        featureCond('box_char_ratio', '<=', 25),
        featureCond('box_corner_ratio', '<=', 10),
        featureCond('arrow_ratio', '<=', 30),
        featureCond('tree_glyph_ratio', '<=', 20),
        featureCond('table_sep', '<=', 10),
        featureCond('indent_ratio', '>=', 100),
      ],
      add: labelAdds(AUTO_UI_LABELS, { diagram: -1.5, code: -1.2, kv: -0.8, prose: 0.8 }),
    },
    // Markdown-heavy blocks with low code brace density are prose.
    {
      when: [
        featureCond('md_markup_ratio', '>=', 110),
        featureCond('brace_code_ratio', '<=', 7),
      ],
      add: labelAdds(AUTO_UI_LABELS, { code: -1.2, prose: 0.3 }),
    },
    // Bullet/numbered prose is not code when code cues are weak.
    {
      when: [
        featureCond('bullet_ratio', '>=', 60),
        featureCond('brace_code_ratio', '<=', 6),
        featureCond('code_kw_ratio', '<=', 30),
      ],
      add: labelAdds(AUTO_UI_LABELS, { code: -0.8, prose: 0.4 }),
    },
    // Short colon-kv-like prose lines without env/ini sections are prose.
    {
      when: [
        featureCond('kv_colon_ratio', '>=', 150),
        featureCond('kv_eq_ratio', '<=', 25),
        featureCond('kv_section_ratio', '<=', 20),
        featureCond('short_line_ratio', '>=', 120),
      ],
      add: labelAdds(AUTO_UI_LABELS, { kv: -0.8, prose: 0.4 }),
    },
    // Comments with real braces -> code fragment.
    {
      when: [
        featureCond('comment_ratio', '>=', 100),
        featureCond('brace_code_ratio', '>=', 8),
      ],
      add: labelAdds(AUTO_UI_LABELS, { code: 0.4 }),
    },
    // Environment/ini assignments lean kv.
    {
      when: [
        featureCond('kv_eq_ratio', '>=', 100),
        featureCond('brace_code_ratio', '<=', 18),
      ],
      add: labelAdds(AUTO_UI_LABELS, { kv: 0.4 }),
    },
  ];
}

function heuristicLangRules() {
  return [
    // JS snippets that also mention Rust-like keywords still lean JS when JS keyword density dominates.
    {
      when: [
        featureCond('kw_js_ratio', '>=', 200),
        featureCond('kw_rust_ratio', '<=', 200),
      ],
      add: labelAdds(AUTO_UI_CODE_LANGS, { js: 0.3 }),
    },
  ];
}

/* --------------------- closed-form ridge regression ---------------------- */

function solveLinear(A, B) {
  const n = A.length;
  const m = B[0].length;
  const M = A.map((row, i) => [...row, ...B[i]]);
  for (let col = 0; col < n; col++) {
    let pivot = col;
    for (let r = col + 1; r < n; r++) if (Math.abs(M[r][col]) > Math.abs(M[pivot][col])) pivot = r;
    [M[col], M[pivot]] = [M[pivot], M[col]];
    const d = M[col][col] || 1e-12;
    for (let c = col; c < n + m; c++) M[col][c] /= d;
    for (let r = 0; r < n; r++) {
      if (r === col) continue;
      const f = M[r][col];
      if (Math.abs(f) < 1e-15) continue;
      for (let c = col; c < n + m; c++) M[r][c] -= f * M[col][c];
    }
  }
  return M.map((row) => row.slice(n));
}

function fitRidge(rows, labels, lambda, maskFrom = -1) {
  const D = F + 1;
  const classes = labels.length;
  const XT = Array.from({ length: D }, () => new Float64Array(D));
  const B = Array.from({ length: D }, () => new Float64Array(classes));
  for (const row of rows) {
    const y = labels.indexOf(row.label);
    if (y < 0) continue;
    const x = new Float64Array(D);
    for (let i = 0; i < F; i++) {
      if (maskFrom >= 0 && i >= maskFrom) continue;
      x[i] = row.x[i] / 255;
    }
    x[F] = 1;
    for (let i = 0; i < D; i++) {
      const xi = x[i];
      if (!xi) continue;
      for (let j = 0; j <= i; j++) XT[i][j] += xi * x[j];
      B[i][y] += xi;
    }
  }
  for (let i = 0; i < D; i++) for (let j = 0; j <= i; j++) XT[j][i] = XT[i][j];
  for (let i = 0; i < D - 1; i++) XT[i][i] += lambda;
  XT[D - 1][D - 1] += 1e-6;
  const W = solveLinear(XT.map((r) => Array.from(r)), B.map((r) => Array.from(r)));
  // Store raw-feature weights (prediction multiplies feature value directly).
  return labels.map((_, k) => {
    const row = new Array(D);
    for (let i = 0; i < F; i++) row[i] = round(W[i][k] / 255, 8);
    row[F] = round(W[F][k], 8);
    return row;
  });
}

function ruleMatches(cond, features) {
  const value = features[cond.f] || 0;
  switch (cond.op) {
    case '>=': return value >= cond.v;
    case '>': return value > cond.v;
    case '<=': return value <= cond.v;
    case '<': return value < cond.v;
    case '==': return value === cond.v;
    case '!=': return value !== cond.v;
    default: return false;
  }
}

function rawLogits(weights, rules, features) {
  const scores = new Array(weights.length).fill(0);
  for (let k = 0; k < weights.length; k++) {
    let sum = 0;
    const w = weights[k];
    for (let i = 0; i < F; i++) sum += features[i] * w[i];
    sum += w[F];
    scores[k] = sum;
  }
  for (const rule of rules) {
    if (rule.when.every((cond) => ruleMatches(cond, features))) {
      for (let k = 0; k < scores.length; k++) scores[k] += rule.add[k] || 0;
    }
  }
  return scores;
}

function softmax(scores, temperature) {
  const denom = Math.max(1e-6, temperature);
  let max = -Infinity;
  for (const s of scores) if (s > max) max = s;
  const exps = scores.map((s) => Math.exp((s - max) / denom));
  const total = exps.reduce((a, b) => a + b, 0) || 1;
  return exps.map((v) => v / total);
}

function calibrateTemperature(weights, rules, rows, labels) {
  let bestT = 1;
  let bestNll = Infinity;
  for (let step = 2; step <= 200; step += 2) {
    const T = step / 100;
    let nll = 0;
    for (const row of rows) {
      const p = softmax(rawLogits(weights, rules, row.x), T);
      const y = labels.indexOf(row.label);
      nll -= Math.log(Math.max(1e-9, p[y]));
    }
    if (nll < bestNll - 1e-9) {
      bestNll = nll;
      bestT = T;
    }
  }
  return Math.round(bestT * 100) / 100;
}

function evaluateModel(model, rows) {
  const labels = model.labels;
  const Kc = labels.length;
  const confusion = Array.from({ length: Kc }, () => new Array(Kc).fill(0));
  let correct = 0;
  let nll = 0;
  const eceBins = Array.from({ length: 10 }, () => ({ n: 0, conf: 0, acc: 0 }));
  for (const row of rows) {
    const p = softmax(rawLogits(model.weights, model.rules, row.x), model.temperature);
    let best = 0;
    for (let k = 1; k < Kc; k++) if (p[k] > p[best]) best = k;
    const y = labels.indexOf(row.label);
    confusion[y][best]++;
    if (best === y) correct++;
    nll -= Math.log(Math.max(1e-9, p[y]));
    const conf = p[best];
    const bin = Math.min(9, Math.floor(conf * 10));
    eceBins[bin].n++;
    eceBins[bin].conf += conf;
    eceBins[bin].acc += best === y ? 1 : 0;
  }
  let ece = 0;
  const N = Math.max(1, rows.length);
  for (const b of eceBins) if (b.n) ece += (b.n / N) * Math.abs(b.acc / b.n - b.conf / b.n);
  const perClass = {};
  let macroP = 0;
  let macroR = 0;
  let macroF1 = 0;
  let supported = 0;
  labels.forEach((label, k) => {
    const tp = confusion[k][k];
    const pred = confusion.reduce((sum, row) => sum + row[k], 0);
    const actual = confusion[k].reduce((a, b) => a + b, 0);
    const precision = pred ? tp / pred : 0;
    const recall = actual ? tp / actual : 0;
    const f1 = precision + recall ? (2 * precision * recall) / (precision + recall) : 0;
    perClass[label] = { precision: round4(precision), recall: round4(recall), f1: round4(f1), support: actual };
    if (actual > 0) {
      supported++;
      macroP += precision;
      macroR += recall;
      macroF1 += f1;
    }
  });
  const denom = Math.max(1, supported);
  return {
    accuracy: round4(correct / N),
    macroPrecision: round4(macroP / denom),
    macroRecall: round4(macroR / denom),
    macroF1: round4(macroF1 / denom),
    logLoss: round4(nll / N),
    ece: round4(ece),
    perClass,
  };
}

function buildModel(rows, labels, lambda, rules, maskFrom = -1, calibrationRows = rows) {
  const weights = fitRidge(rows, labels, lambda, maskFrom);
  // Round rule adds as well so serialized output is stable across runs.
  const roundedRules = rules.map((rule) => ({ when: rule.when, add: rule.add.map((v) => round(v, 4)) }));
  const temperature = calibrateTemperature(weights, roundedRules, calibrationRows, labels);
  return {
    source: 'auto-ui',
    version: 3,
    approach: 'heuristic-ridge',
    labels,
    features: AUTO_UI_FEATURES,
    featureCount: F,
    leafScale: 1,
    temperature,
    weights,
    rules: roundedRules,
  };
}

function writeModelSource(path, constName, model, comment) {
  const lines = [];
  lines.push('// AUTO-GENERATED by train/train.mjs — do not edit by hand.');
  lines.push('// Regenerate with: npm run train.');
  lines.push(`// ${comment}`);
  lines.push('// Heuristic-ridge model: closed-form ridge weights + explicit heuristic rules (no gradient descent).');
  lines.push('');
  lines.push(`export const ${constName} = {`);
  lines.push('  version: 3,');
  lines.push('  approach: "heuristic-ridge",');
  lines.push('  leafScale: 1,');
  lines.push(`  temperature: ${model.temperature},`);
  lines.push(`  labels: ${JSON.stringify(model.labels)},`);
  lines.push(`  features: ${JSON.stringify(model.features)},`);
  lines.push('  weights: [');
  for (const w of model.weights) lines.push(`    ${JSON.stringify(w)},`);
  lines.push('  ],');
  lines.push('  rules: [');
  for (const rule of model.rules) lines.push(`    ${JSON.stringify(rule)},`);
  lines.push('  ],');
  lines.push('} as const;');
  lines.push('');
  return lines.join('\n');
}

function writeModelJson(model) {
  return (
    JSON.stringify(
      {
        source: model.source,
        version: model.version,
        approach: model.approach,
        leafScale: model.leafScale,
        temperature: model.temperature,
        labels: model.labels,
        features: model.features,
        featureCount: model.featureCount,
        weights: model.weights,
        rules: model.rules,
      },
      null,
      1
    ) + '\n'
  );
}

function matrixFromTexts(samples) {
  return samples.map((sample) => ({ label: sample.label, x: extractAutoUiFeatures(sample.text) }));
}

function matrixFromReal(rows) {
  return rows.map((row) => ({ label: row.y, x: row.x }));
}

async function main() {
  const tStart = Date.now();
  console.log(`auto-ui heuristic-ridge: features=${F} blockClasses=${K} langClasses=${LK}`);
  const blockSynth = generateCorpus({
    seed: 20261226,
    trainPerFamily: 24,
    holdoutPerFamily: 16,
    labels: AUTO_UI_LABELS,
  });
  const langSynth = generateLangCorpus({
    seed: 20261227,
    trainPerFamily: 24,
    holdoutPerFamily: 16,
    labels: AUTO_UI_CODE_LANGS,
  });
  const real = loadRealFeatures();
  const realBlock = real.rows.filter((r) => r.k === 'b');
  const realLang = real.rows.filter((r) => r.k === 'l');
  const blockRealTrain = capByLabel(realBlock.filter((r) => r.h === 0), 220);
  const blockRealHold = capByLabel(realBlock.filter((r) => r.h === 1), 160);
  const langRealTrain = capByLabel(realLang.filter((r) => r.h === 0), 140);
  const langRealHold = capByLabel(realLang.filter((r) => r.h === 1), 100);

  const blockTrain = [...matrixFromTexts(blockSynth.train), ...matrixFromReal(blockRealTrain)];
  const blockHoldSynth = matrixFromTexts(blockSynth.holdout);
  const blockHoldReal = matrixFromReal(blockRealHold);
  const blockHoldAll = [...blockHoldSynth, ...blockHoldReal];

  const langTrain = [...matrixFromTexts(langSynth.train), ...matrixFromReal(langRealTrain)];
  const langHoldSynth = matrixFromTexts(langSynth.holdout);
  const langHoldReal = matrixFromReal(langRealHold);
  const langHoldAll = [...langHoldSynth, ...langHoldReal];

  const blockModel = buildModel(blockTrain, AUTO_UI_LABELS, 0.1, heuristicBlockRules(), -1, blockHoldAll);
  const langModel = buildModel(langTrain, AUTO_UI_CODE_LANGS, 30, heuristicLangRules(), AUTO_UI_WORD_HASH_START, langHoldAll);

  const blockMetricsTrain = evaluateModel(blockModel, blockTrain);
  const blockMetricsSynth = evaluateModel(blockModel, blockHoldSynth);
  const blockMetricsReal = evaluateModel(blockModel, blockHoldReal);
  const blockMetricsAll = evaluateModel(blockModel, blockHoldAll);
  const langMetricsTrain = evaluateModel(langModel, langTrain);
  const langMetricsSynth = evaluateModel(langModel, langHoldSynth);
  const langMetricsReal = evaluateModel(langModel, langHoldReal);
  const langMetricsAll = evaluateModel(langModel, langHoldAll);

  const blockSrc = writeModelSource(
    MODEL_PATH,
    'AUTO_UI_MODEL',
    blockModel,
    `Heuristic-ridge block router: holdout synth=${blockMetricsSynth.accuracy}, real=${blockMetricsReal.accuracy}.`
  );
  const langSrc = writeModelSource(
    LANG_MODEL_PATH,
    'AUTO_UI_LANG_MODEL',
    langModel,
    `Heuristic-ridge code language detector: holdout synth=${langMetricsSynth.accuracy}, real=${langMetricsReal.accuracy}.`
  );
  const blockJson = writeModelJson(blockModel);
  const langJson = writeModelJson(langModel);
  const blockBytes = Buffer.byteLength(blockSrc, 'utf8');
  const langBytes = Buffer.byteLength(langSrc, 'utf8');
  const blockHash = createHash('sha256').update(blockSrc).digest('hex').slice(0, 16);
  const langHash = createHash('sha256').update(langSrc).digest('hex').slice(0, 16);

  const gates = {
    blockSynthAccuracy: 0.92,
    blockSynthMacroF1: 0.88,
    blockRealAccuracy: 0.8,
    blockRealMacroF1: 0.65,
    langSynthAccuracy: 0.85,
    langRealAccuracy: 0.7,
    maxBlockModelBytes: 260 * 1024,
    maxLangModelBytes: 160 * 1024,
  };
  const gateFailures = [];
  if (blockMetricsSynth.accuracy < gates.blockSynthAccuracy) gateFailures.push(`block synth accuracy ${blockMetricsSynth.accuracy}`);
  if (blockMetricsSynth.macroF1 < gates.blockSynthMacroF1) gateFailures.push(`block synth macroF1 ${blockMetricsSynth.macroF1}`);
  if (realBlock.length && blockMetricsReal.accuracy < gates.blockRealAccuracy) gateFailures.push(`block real accuracy ${blockMetricsReal.accuracy}`);
  if (realBlock.length && blockMetricsReal.macroF1 < gates.blockRealMacroF1) gateFailures.push(`block real macroF1 ${blockMetricsReal.macroF1}`);
  if (langMetricsSynth.accuracy < gates.langSynthAccuracy) gateFailures.push(`lang synth accuracy ${langMetricsSynth.accuracy}`);
  if (realLang.length && langMetricsReal.accuracy < gates.langRealAccuracy) gateFailures.push(`lang real accuracy ${langMetricsReal.accuracy}`);
  if (blockBytes > gates.maxBlockModelBytes) gateFailures.push(`block model ${blockBytes} bytes > ${gates.maxBlockModelBytes}`);
  if (langBytes > gates.maxLangModelBytes) gateFailures.push(`lang model ${langBytes} bytes > ${gates.maxLangModelBytes}`);

  let baseline = null;
  if (existsSync(BASELINE_METRICS_PATH)) {
    const prior = JSON.parse(readFileSync(BASELINE_METRICS_PATH, 'utf8'));
    baseline = {
      block: prior.block
        ? {
            holdoutSynth: prior.block.holdoutSynth,
            holdoutReal: prior.block.holdoutReal,
            holdoutAll: prior.block.holdoutAll,
            modelBytes: prior.block.modelBytes,
          }
        : null,
      lang: prior.lang
        ? {
            holdoutSynth: prior.lang.holdoutSynth,
            holdoutReal: prior.lang.holdoutReal,
            holdoutAll: prior.lang.holdoutAll,
            modelBytes: prior.lang.modelBytes,
          }
        : null,
    };
  }

  const metrics = {
    version: 3,
    approach: 'heuristic-ridge',
    features: F,
    blockClasses: K,
    langClasses: LK,
    data: {
      block: { synthTrain: blockSynth.train.length, synthHoldout: blockSynth.holdout.length, realRows: realBlock.length, realTrainKept: blockRealTrain.length, realHoldoutKept: blockRealHold.length },
      lang: { synthTrain: langSynth.train.length, synthHoldout: langSynth.holdout.length, realRows: realLang.length, realTrainKept: langRealTrain.length, realHoldoutKept: langRealHold.length },
      realFeaturesSha: real.sha || null,
    },
    block: {
      modelBytes: blockBytes,
      modelHash: blockHash,
      weightRows: blockModel.weights.length,
      ruleCount: blockModel.rules.length,
      temperature: blockModel.temperature,
      train: blockMetricsTrain,
      holdoutSynth: blockMetricsSynth,
      holdoutReal: blockMetricsReal,
      holdoutAll: blockMetricsAll,
    },
    lang: {
      modelBytes: langBytes,
      modelHash: langHash,
      weightRows: langModel.weights.length,
      ruleCount: langModel.rules.length,
      temperature: langModel.temperature,
      train: langMetricsTrain,
      holdoutSynth: langMetricsSynth,
      holdoutReal: langMetricsReal,
      holdoutAll: langMetricsAll,
    },
    baseline,
    gates,
    gateFailures,
  };

  const reportModel = (name, all, holdSynth, holdReal) => {
    console.log(`${name}: synthAcc=${holdSynth.accuracy} realAcc=${holdReal.accuracy} allAcc=${all.accuracy} macroF1(real)=${holdReal.macroF1} logLoss=${holdReal.logLoss} ece=${holdReal.ece}`);
  };
  reportModel('block', blockMetricsAll, blockMetricsSynth, blockMetricsReal);
  reportModel('lang', langMetricsAll, langMetricsSynth, langMetricsReal);
  console.log(`models: block=${blockBytes}B/${blockModel.rules.length}rules/${blockHash} lang=${langBytes}B/${langModel.rules.length}rules/${langHash} elapsed=${((Date.now() - tStart) / 1000).toFixed(1)}s`);

  if (CHECK) {
    const pairs = [
      [MODEL_PATH, blockSrc],
      [LANG_MODEL_PATH, langSrc],
      [JSON_MODEL_PATH, blockJson],
      [JSON_LANG_MODEL_PATH, langJson],
    ];
    for (const [path, expected] of pairs) {
      const current = existsSync(path) ? readFileSync(path, 'utf8') : '';
      if (current !== expected) {
        console.error(`auto-ui --check: ${path} does not match deterministic heuristic-ridge artifacts`);
        process.exit(1);
      }
    }
    if (gateFailures.length) {
      console.error('auto-ui --check: quality gates failed: ' + gateFailures.join('; '));
      process.exit(1);
    }
    console.log('auto-ui --check: heuristic-ridge models reproducible and quality gates pass');
    return;
  }

  for (const path of [MODEL_PATH, LANG_MODEL_PATH, JSON_MODEL_PATH, JSON_LANG_MODEL_PATH, METRICS_PATH]) {
    mkdirSync(dirname(path), { recursive: true });
  }
  writeFileSync(MODEL_PATH, blockSrc);
  writeFileSync(LANG_MODEL_PATH, langSrc);
  writeFileSync(JSON_MODEL_PATH, blockJson);
  writeFileSync(JSON_LANG_MODEL_PATH, langJson);
  writeFileSync(METRICS_PATH, JSON.stringify(metrics, null, 2) + '\n');
  console.log(`wrote ${MODEL_PATH}`);
  console.log(`wrote ${LANG_MODEL_PATH}`);
  console.log(`wrote ${JSON_MODEL_PATH}`);
  console.log(`wrote ${JSON_LANG_MODEL_PATH}`);
  console.log(`wrote ${METRICS_PATH}`);
  if (gateFailures.length) {
    console.error('auto-ui: quality gate failure: ' + gateFailures.join('; '));
    process.exit(1);
  }
}

await main();
