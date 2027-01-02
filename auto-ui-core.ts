// Auto-UI runtime: text sanitization + heuristic-ridge decision inference.
//
// Two committed model artifacts are produced by train/train.mjs from the
// shared 113-feature extractor in auto-ui-features.ts (closed-form ridge
// weights + explicit heuristic rules; legacy tree ensembles remain supported):
//   - auto-ui-model.ts      12-class block/UI router
//   - auto-ui-lang-model.ts 11-class code-language detector
// Inference is integer-only until the final softmax (plus a calibrated
// temperature), so it is deterministic and tiny. Rendering stays in
// markdown.ts: this module only answers "what kind of block is this, how sure
// am I, and which code language does it look like?" — callers must still
// validate structure and fall back losslessly when a renderer cannot preserve
// the source.

import {
  extractAutoUiFeatures,
  AUTO_UI_LABELS,
  AUTO_UI_FEATURES,
  AUTO_UI_CODE_LANGS,
  AUTO_UI_WORD_HASH_START,
  type AutoUiLabel,
  type AutoUiCodeLang,
  AUTO_UI_LINK_LABELS,
  type AutoUiLinkLabel,
  AUTO_UI_LINK_LAYOUT_LABELS,
  type AutoUiLinkLayoutLabel,
  AUTO_UI_PROGRESS_STAGE_LABELS,
  type AutoUiProgressStage,
  AUTO_UI_TABLE_LAYOUT_LABELS,
  type AutoUiTableLayout,
  AUTO_UI_LIST_LAYOUT_LABELS,
  type AutoUiListLayout,
  AUTO_UI_PRESENTATION_LABELS,
  type AutoUiPresentationLabel,
} from './auto-ui-features.js';
// @ts-ignore - generated TS module without literal tuple narrowing
import { AUTO_UI_MODEL } from './auto-ui-model.js';
// @ts-ignore - generated TS module without literal tuple narrowing
import { AUTO_UI_LANG_MODEL } from './auto-ui-lang-model.js';
import { classifyBlockByCode, classifyLangByCode, classifyLinkByCode, classifyLinkLayoutByCode, classifyProgressStageByCode, classifyTableLayoutByCode, classifyListLayoutByCode, classifyPresentationByCode, conciseTitleByCode, summaryFromMarkdownByCode } from './auto-ui-policies.js';

type TreeNode = number[] | [number, number, TreeNode, TreeNode];

const MODEL: any = AUTO_UI_MODEL;
const LANG_MODEL: any = AUTO_UI_LANG_MODEL;
const LABELS: readonly AutoUiLabel[] = AUTO_UI_LABELS;
const LANG_LABELS: readonly AutoUiCodeLang[] = AUTO_UI_CODE_LANGS;
const LEAF_SCALE: number = Number(MODEL.leafScale) || 32;
const TEMPERATURE: number = Number(MODEL.temperature) || 1;
const LANG_LEAF_SCALE: number = Number(LANG_MODEL.leafScale) || 32;
const LANG_TEMPERATURE: number = Number(LANG_MODEL.temperature) || 1;
const TREES: TreeNode[][] = MODEL.trees;
const LANG_TREES: TreeNode[][] = LANG_MODEL.trees;

export type AutoUiPrediction = {
  label: AutoUiLabel;
  confidence: number;
  /** Top-1 minus top-2 calibrated softmax probability (decision margin). */
  margin: number;
  /** Normalized Shannon entropy in [0, 1] (0 = certain, 1 = uniform). */
  entropy: number;
  /** Raw softmax probabilities for every label, rounded to 4 decimals. */
  scores: Record<string, number>;
  /** Quantized integer feature vector, exposed for diagnostics and tests. */
  features: number[];
  /** Human-readable policy reason. */
  reason?: string;
};

function walkTree(tree: TreeNode, x: number[]): number {
  let node: any = tree;
  while (node.length === 4) {
    node = x[node[0]] <= node[1] ? node[2] : node[3];
  }
  return node[0] as number;
}

type HeuristicRule = {
  when?: Array<{ f: number; op: string; v: number }>;
  add?: number[];
};

function ruleMatches(cond: { f: number; op: string; v: number }, features: number[]): boolean {
  const value = features[cond.f] ?? 0;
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

function predict(model: any, labels: readonly string[], text: string, maskWordHash = false): { label: string; confidence: number; margin: number; entropy: number; scores: Record<string, number>; features: number[] } {
  const features = extractAutoUiFeatures(text);
  if (maskWordHash) {
    for (let i = AUTO_UI_WORD_HASH_START; i < features.length; i++) features[i] = 0;
  }
  const K = labels.length;
  const rawScores = new Array<number>(K).fill(0);
  const trees: TreeNode[][] = model.trees || [];
  for (let k = 0; k < trees.length && k < K; k++) {
    let sum = 0;
    const classTrees = trees[k] || [];
    for (let t = 0; t < classTrees.length; t++) sum += walkTree(classTrees[t], features);
    rawScores[k] += sum;
  }
  const weights: number[][] = model.weights || [];
  for (let k = 0; k < weights.length && k < K; k++) {
    const w = weights[k];
    let sum = 0;
    for (let i = 0; i < features.length; i++) sum += features[i] * (w[i] ?? 0);
    sum += w[features.length] ?? 0;
    rawScores[k] += sum;
  }
  const rules: HeuristicRule[] = model.rules || [];
  for (const rule of rules) {
    const conds = rule.when || [];
    if (conds.length > 0 && conds.every((c) => ruleMatches(c, features))) {
      const add = rule.add || [];
      for (let k = 0; k < K; k++) rawScores[k] += add[k] ?? 0;
    }
  }
  const scale = Number(model.leafScale) || 32;
  const temperature = Number(model.temperature) || 1;
  let max = -Infinity;
  for (let k = 0; k < rawScores.length; k++) if (rawScores[k] > max) max = rawScores[k];
  const denom = scale * temperature;
  const exps = rawScores.map((v) => Math.exp((v - max) / denom));
  const total = exps.reduce((a, b) => a + b, 0) || 1;
  let best = 0;
  let secondProb = 0;
  let h = 0;
  const probs = new Array<number>(K);
  for (let k = 0; k < exps.length; k++) {
    const p = exps[k] / total;
    probs[k] = p;
    if (p > 1e-12) h -= p * Math.log(p);
    if (p > probs[best]) best = k;
  }
  for (let k = 0; k < probs.length; k++) {
    if (k !== best && probs[k] > secondProb) secondProb = probs[k];
  }
  const maxH = Math.log(Math.max(2, K));
  const scores: Record<string, number> = {};
  for (let k = 0; k < K; k++) scores[labels[k]] = Math.round(probs[k] * 10000) / 10000;
  return {
    label: labels[best],
    confidence: Math.round(probs[best] * 10000) / 10000,
    margin: Math.round(Math.max(0, probs[best] - secondProb) * 10000) / 10000,
    entropy: Math.round(Math.min(1, Math.max(0, h / maxH)) * 10000) / 10000,
    scores,
    features,
  };
}

/**
 * Sanitize raw user/model text before rendering: strip ANSI escape sequences,
 * C0 control bytes, zero-width/bidi controls, normalize CR/CRLF, trim trailing
 * spaces and collapse 3+ blank lines. Visible content is never altered.
 */
export function sanitizeAutoUiText(raw: unknown): string {
  let s = String(raw ?? '');
  if (!s) return '';
  // OSC / DCS / CSI escape sequences (colors, hyperlinks, terminal titles).
  s = s.replace(/\x1b\][^\x07\x1b]{0,2048}(?:\x07|\x1b\\)/g, '');
  s = s.replace(/\x1b\[[0-9;?]*[ -/]*[@-~]/g, '');
  s = s.replace(/\x1b[@-_]/g, '');
  // Remaining C0 controls except tab/newline; plus DEL and C1 controls.
  s = s.replace(/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f\x85]/g, '');
  // Zero-width and bidi override characters.
  s = s.replace(/[\u200b-\u200f\u202a-\u202e\u2060-\u2064\ufeff]/g, '');
  // Normalize line endings; a bare CR is a terminal progress overwrite: keep all segments visible.
  s = s.replace(/\r\n?/g, '\n');
  s = s
    .split('\n')
    .map((line) => line.replace(/[ \t]+$/g, ''))
    .join('\n')
    .replace(/\n{3,}/g, '\n\n');
  return s;
}

function policyToPrediction(
  text: string,
  result: { label: string; confidence: number; margin: number; reason: string },
  labels: readonly string[],
  maskWordHash = false,
): AutoUiPrediction {
  const features = extractAutoUiFeatures(text);
  if (maskWordHash) {
    for (let i = AUTO_UI_WORD_HASH_START; i < features.length; i++) features[i] = 0;
  }
  const k = labels.length;
  const winner = labels.indexOf(result.label);
  const confidence = Math.max(0, Math.min(0.9999, Number(result.confidence) || 0));
  const margin = Math.max(0, Math.min(1, Number(result.margin) || 0));
  const rest = k > 1 ? (1 - confidence) / (k - 1) : 0;
  const probs = labels.map((_, index) => (index === winner ? confidence : rest));
  let h = 0;
  for (const p of probs) if (p > 1e-12) h -= p * Math.log(p);
  const maxH = Math.log(Math.max(2, k));
  const entropy = Math.min(1, Math.max(0, h / maxH));
  const scores: Record<string, number> = {};
  for (let index = 0; index < k; index++) scores[labels[index]] = Math.round(probs[index] * 10000) / 10000;
  return {
    label: result.label,
    confidence: Math.round(confidence * 10000) / 10000,
    margin: Math.round(margin * 10000) / 10000,
    entropy: Math.round(entropy * 10000) / 10000,
    scores,
    features,
    reason: result.reason,
  } as AutoUiPrediction;
}

/**
 * Classify one raw block into the Auto-UI taxonomy with the pure-code
 * Heuristic-Learning policy. Pure and deterministic.
 */
export function classifyAutoUiBlock(raw: unknown): AutoUiPrediction {
  const text = String(raw ?? '');
  return policyToPrediction(text, classifyBlockByCode(text), LABELS, false);
}

/** Classify the code language of a code-like block (11 languages) by pure code. */
export function classifyCodeLanguage(raw: unknown): AutoUiPrediction & { lang: AutoUiCodeLang } {
  const text = String(raw ?? '');
  const result = classifyLangByCode(text);
  const prediction = policyToPrediction(text, result, LANG_LABELS, true);
  return { ...prediction, lang: result.label };
}

export type AutoUiLinkPrediction = {
  label: AutoUiLinkLabel;
  confidence: number;
  margin: number;
  reason: string;
};

/** Classify whether a link needs developer permission (`restricted`) or is `public`. */
export function classifyLinkPermission(raw: unknown): AutoUiLinkPrediction {
  const result = classifyLinkByCode(String(raw ?? ''));
  return {
    label: result.label,
    confidence: Math.round(Math.max(0, Math.min(0.9999, result.confidence)) * 10000) / 10000,
    margin: Math.round(Math.max(0, Math.min(1, result.margin)) * 10000) / 10000,
    reason: result.reason,
  };
}

export type AutoUiLinkLayoutPrediction = {
  label: AutoUiLinkLayoutLabel;
  confidence: number;
  margin: number;
  reason: string;
};

/** Classify whether a link line puts its button after text on the same row (`inline`) or alone (`standalone`). */
export function classifyLinkLayout(raw: unknown): AutoUiLinkLayoutPrediction {
  const result = classifyLinkLayoutByCode(String(raw ?? ''));
  return {
    label: result.label,
    confidence: Math.round(Math.max(0, Math.min(0.9999, result.confidence)) * 10000) / 10000,
    margin: Math.round(Math.max(0, Math.min(1, result.margin)) * 10000) / 10000,
    reason: result.reason,
  };
}

export type AutoUiProgressStagePrediction = {
  label: AutoUiProgressStage;
  confidence: number;
  margin: number;
  reason: string;
};

/** Classify execution progress stage from a full `tool · detail` string. */
export function classifyProgressStage(raw: unknown): AutoUiProgressStagePrediction {
  const result = classifyProgressStageByCode(String(raw ?? ''));
  return {
    label: result.label,
    confidence: Math.round(Math.max(0, Math.min(0.9999, result.confidence)) * 10000) / 10000,
    margin: Math.round(Math.max(0, Math.min(1, result.margin)) * 10000) / 10000,
    reason: result.reason,
  };
}

export type AutoUiTableLayoutPrediction = {
  label: AutoUiTableLayout;
  confidence: number;
  margin: number;
  reason: string;
};

/** Classify Markdown table layout from its header row (kv_rows/native_table/row_cards). */
export function classifyTableLayout(raw: unknown): AutoUiTableLayoutPrediction {
  const result = classifyTableLayoutByCode(String(raw ?? ''));
  return {
    label: result.label,
    confidence: Math.round(Math.max(0, Math.min(0.9999, result.confidence)) * 10000) / 10000,
    margin: Math.round(Math.max(0, Math.min(1, result.margin)) * 10000) / 10000,
    reason: result.reason,
  };
}

export type AutoUiListLayoutPrediction = {
  label: AutoUiListLayout;
  confidence: number;
  margin: number;
  reason: string;
};

/** Classify a section body as layered nested bullet groups or a flat list. */
export function classifyListLayout(raw: unknown): AutoUiListLayoutPrediction {
  const result = classifyListLayoutByCode(String(raw ?? ''));
  return {
    label: result.label,
    confidence: Math.round(Math.max(0, Math.min(0.9999, result.confidence)) * 10000) / 10000,
    margin: Math.round(Math.max(0, Math.min(1, result.margin)) * 10000) / 10000,
    reason: result.reason,
  };
}

/** Concise header title (<=24 CJK / 48 ASCII chars) from Markdown lead text. */
export type AutoUiPresentationPrediction = {
  label: AutoUiPresentationLabel;
  confidence: number;
  margin: number;
  reason: string;
};

/** Classify a section/card into an adaptive presentation role (lead/risk/.../detail). */
export function classifyPresentation(raw: unknown): AutoUiPresentationPrediction {
  const result = classifyPresentationByCode(String(raw ?? ''));
  return {
    label: result.label,
    confidence: Math.round(Math.max(0, Math.min(0.9999, result.confidence)) * 10000) / 10000,
    margin: Math.round(Math.max(0, Math.min(1, result.margin)) * 10000) / 10000,
    reason: result.reason,
  };
}

export function conciseTitle(raw: unknown, maxChars = 24): string {
  return conciseTitleByCode(String(raw ?? ''), maxChars);
}

/** Markdown prose summary that skips tables, lists, headings and fences. */
export function summaryFromMarkdown(raw: unknown, fallback = '', maxChars = 240): string {
  return summaryFromMarkdownByCode(String(raw ?? ''), String(fallback ?? ''), maxChars);
}

export function autoUiModelInfo(): {
  mode: string; version: number; labels: string[]; features: string[]; langLabels: string[]; linkLabels: string[]; linkLayoutLabels: string[]; progressStageLabels: string[]; tableLayoutLabels: string[]; listLayoutLabels: string[]; presentationLabels: string[];
  blockPolicy: string; langPolicy: string; linkPolicy: string; linkLayoutPolicy: string; tableLayoutPolicy: string; presentationPolicy: string; policySourceBytes: number;
} {
  return {
    mode: 'pure-code',
    version: 9,
    labels: LABELS.slice(),
    features: AUTO_UI_FEATURES.slice(),
    langLabels: LANG_LABELS.slice(),
    linkLabels: AUTO_UI_LINK_LABELS.slice(),
    linkLayoutLabels: AUTO_UI_LINK_LAYOUT_LABELS.slice(),
    progressStageLabels: AUTO_UI_PROGRESS_STAGE_LABELS.slice(),
    tableLayoutLabels: AUTO_UI_TABLE_LAYOUT_LABELS.slice(),
    listLayoutLabels: AUTO_UI_LIST_LAYOUT_LABELS.slice(),
    presentationLabels: AUTO_UI_PRESENTATION_LABELS.slice(),
    blockPolicy: 'classifyBlockByCode',
    langPolicy: 'classifyLangByCode',
    linkPolicy: 'classifyLinkByCode',
    linkLayoutPolicy: 'classifyLinkLayoutByCode',
    tableLayoutPolicy: 'classifyTableLayoutByCode',
    presentationPolicy: 'classifyPresentationByCode',
    policySourceBytes: 33670,
  };
}
