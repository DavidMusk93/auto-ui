import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  classifyAutoUiBlock,
  classifyCodeLanguage,
  sanitizeAutoUiText,
  autoUiModelInfo,
} from '../dist/auto-ui-core.js';
import {
  extractAutoUiFeatures,
  AUTO_UI_LABELS,
  AUTO_UI_FEATURES,
  AUTO_UI_CODE_LANGS,
} from '../dist/auto-ui-features.js';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const golden = JSON.parse(readFileSync(join(root, 'tests', 'golden.json'), 'utf8'));

test('model artifacts expose shared labels and feature contract', () => {
  const info = autoUiModelInfo();
  assert.deepEqual(info.labels, [...AUTO_UI_LABELS]);
  assert.deepEqual(info.features, [...AUTO_UI_FEATURES]);
  assert.deepEqual(info.langLabels, [...AUTO_UI_CODE_LANGS]);
  assert.equal(info.features.length, 113);
  assert.equal(info.treeCount, 0);
  assert.equal(info.linearClasses, 12);
  assert.equal(info.ruleCount, 6);
  assert.equal(info.langTreeCount, 0);
  assert.equal(info.langLinearClasses, 11);
  assert.equal(info.langRuleCount, 1);
  const block = JSON.parse(readFileSync(join(root, 'models', 'auto-ui-model.json'), 'utf8'));
  const lang = JSON.parse(readFileSync(join(root, 'models', 'auto-ui-lang-model.json'), 'utf8'));
  assert.equal(block.featureCount, 113);
  assert.equal(lang.featureCount, 113);
  assert.equal(block.approach, 'heuristic-ridge');
  assert.equal(lang.approach, 'heuristic-ridge');
  assert.equal(block.weights.length, 12);
  assert.equal(lang.weights.length, 11);
  assert.equal(block.rules.length, 6);
  assert.equal(lang.rules.length, 1);
});

test('golden fixture matches features, predictions and sanitizer exactly', () => {
  for (const sample of golden.samples) {
    const features = extractAutoUiFeatures(sample.text);
    assert.deepEqual(features, sample.features, `features mismatch: ${sample.name}`);
    const block = classifyAutoUiBlock(sample.text);
    assert.equal(block.label, sample.block.label, `block label ${sample.name}`);
    assert.ok(Math.abs(block.confidence - sample.block.confidence) < 0.002, `block confidence ${sample.name}`);
    assert.ok(Math.abs(block.margin - sample.block.margin) < 0.002, `block margin ${sample.name}`);
    assert.ok(Math.abs(block.entropy - sample.block.entropy) < 0.002, `block entropy ${sample.name}`);
    const lang = classifyCodeLanguage(sample.text);
    assert.equal(lang.lang, sample.lang.label, `lang label ${sample.name}`);
    assert.ok(Math.abs(lang.confidence - sample.lang.confidence) < 0.002, `lang confidence ${sample.name}`);
    assert.ok(Math.abs(lang.margin - sample.lang.margin) < 0.002, `lang margin ${sample.name}`);
    assert.ok(Math.abs(lang.entropy - sample.lang.entropy) < 0.002, `lang entropy ${sample.name}`);
  }
  const last = golden.samples[golden.samples.length - 1];
  assert.equal(sanitizeAutoUiText(last.text), golden.sanitize);
});

test('sanitizer strips ANSI/control/zero-width and normalizes blank lines', () => {
  assert.equal(sanitizeAutoUiText('\u001b[31mred\u001b[0m\u200b text'), 'red text');
  assert.equal(sanitizeAutoUiText('a\r\nb  '), 'a\nb');
  assert.equal(sanitizeAutoUiText('a\n\n\n\nb'), 'a\n\nb');
});

test('classifier separates representative labels', () => {
  assert.equal(classifyAutoUiBlock('| a | b |\n| --- | --- |\n| 1 | 2 |').label, 'table');
  assert.equal(classifyAutoUiBlock('- [x] one\n- [ ] two').label, 'checklist');
  assert.equal(classifyAutoUiBlock('diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b').label, 'diff');
  assert.equal(classifyAutoUiBlock('{"series": [1, 2, 3], "values": [10, 20, 30], "labels": ["a", "b", "c"]}').label, 'chart-data');
  assert.equal(classifyCodeLanguage('def check(items):\n    return [x for x in items if x > 2]').lang, 'py');
  assert.equal(classifyCodeLanguage('fn main() {\n    println!("hi");\n}').lang, 'rust');
});
