import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  classifyAutoUiBlock,
  classifyCodeLanguage,
  classifyLinkPermission,
  classifyLinkLayout,
  classifyProgressStage,
  classifyTableLayout,
  classifyPresentation,
  conciseTitle,
  summaryFromMarkdown,
  classifyListLayout,
  sanitizeAutoUiText,
  autoUiModelInfo,
} from '../dist/auto-ui-core.js';
import {
  extractAutoUiFeatures,
  AUTO_UI_LABELS,
  AUTO_UI_FEATURES,
  AUTO_UI_CODE_LANGS,
  AUTO_UI_LINK_LABELS,
  AUTO_UI_LINK_LAYOUT_LABELS,
  AUTO_UI_PROGRESS_STAGE_LABELS,
  AUTO_UI_TABLE_LAYOUT_LABELS,
  AUTO_UI_PRESENTATION_LABELS,
} from '../dist/auto-ui-features.js';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const golden = JSON.parse(readFileSync(join(root, 'tests', 'golden.json'), 'utf8'));

test('pure-code policies expose shared labels and feature contract', () => {
  const info = autoUiModelInfo();
  assert.equal(info.mode, 'pure-code');
  assert.equal(info.blockPolicy, 'classifyBlockByCode');
  assert.equal(info.langPolicy, 'classifyLangByCode');
  assert.deepEqual(info.labels, [...AUTO_UI_LABELS]);
  assert.deepEqual(info.features, [...AUTO_UI_FEATURES]);
  assert.deepEqual(info.langLabels, [...AUTO_UI_CODE_LANGS]);
  assert.deepEqual(info.linkLabels, [...AUTO_UI_LINK_LABELS]);
  assert.deepEqual(info.linkLayoutLabels, [...AUTO_UI_LINK_LAYOUT_LABELS]);
  assert.deepEqual(info.progressStageLabels, [...AUTO_UI_PROGRESS_STAGE_LABELS]);
  assert.deepEqual(info.tableLayoutLabels, [...AUTO_UI_TABLE_LAYOUT_LABELS]);
  assert.deepEqual(info.presentationLabels, [...AUTO_UI_PRESENTATION_LABELS]);
  assert.equal(info.presentationPolicy, 'classifyPresentationByCode');
  assert.equal(info.linkPolicy, 'classifyLinkByCode');
  assert.equal(info.linkLayoutPolicy, 'classifyLinkLayoutByCode');
  assert.equal(info.features.length, 113);
  const block = JSON.parse(readFileSync(join(root, 'models', 'auto-ui-model.json'), 'utf8'));
  const lang = JSON.parse(readFileSync(join(root, 'models', 'auto-ui-lang-model.json'), 'utf8'));
  assert.equal(block.featureCount, 113);
  assert.equal(lang.featureCount, 113);
});

test('verification bullets stay prose and summary skips structural markdown', () => {
  const bullets = '- d2 CF velox focused：`suite` 通过 88 个测试，1/1 ctest passed。\n- Gateway `NativeLoaderSuite`：13/13 passed，`BUILD SUCCESS`。';
  assert.equal(classifyAutoUiBlock(bullets).label, 'prose');
  assert.equal(
    summaryFromMarkdown('| 仓库 | 分支 |\n| --- | --- |\n| tide/velox | main |\n\n已刷新原生引擎并完成 Gateway 验证。', ''),
    '已刷新原生引擎并完成 Gateway 验证。'
  );
  assert.equal(
    summaryFromMarkdown('## 交付结果\n\n| 仓库 | 分支 |\n| --- | --- |\n| tide/velox | main |', 'fallback'),
    'fallback'
  );
});

test('adaptive presentation policy separates lead/risk/benefit/metric/verification/action/detail', () => {
  const samples = [
    ['lead', '结论\n已完成核心改动，摘要与交付结果如下。'],
    ['risk', '风险与回滚\n严重：旧队列阻塞导致写入失败，需立即回滚。'],
    ['benefit', '收益\n延迟下降 35%，吞吐提升 20%，收益明显。'],
    ['metric', '指标\n| 项 | 值 |\n| --- | --- |\n| p99 | 12% |'],
    ['verification', '验证\n- cargo test 13/13 passed\n- readback 校验通过'],
    ['action', '下一步\n- 请确认是否回滚\n- 跟进剩余待办与后续行动'],
    ['detail', '详情\n背景说明与参考文档，变更历史记录如下。'],
    ['detail', ''],
  ];
  for (const [expected, text] of samples) {
    const prediction = classifyPresentation(text);
    assert.equal(prediction.label, expected, `presentation ${text}`);
    assert.ok(prediction.confidence >= 0.8);
  }
});

test('nested bold bullet groups are classified for layered sections', () => {
  const body = '- **mirror 实测**（node00:7540）：\n  - 超时返回 error，rows=0\n  - cancel-to-stop 764ms\n- **TLA 建模**：\n  - baseline pass\n  - 6 mutations fail';
  assert.equal(classifyListLayout(body).label, 'nested_sections');
  assert.equal(classifyListLayout('- plain item\n- another item').label, 'flat_list');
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
  assert.ok(golden.links.length >= 10);
  for (const sample of golden.links) {
    const link = classifyLinkPermission(sample.text);
    assert.equal(link.label, sample.label, `link label ${sample.name}`);
    assert.ok(Math.abs(link.confidence - sample.confidence) < 0.002, `link confidence ${sample.name}`);
    assert.ok(Math.abs(link.margin - sample.margin) < 0.002, `link margin ${sample.name}`);
    assert.equal(link.reason, sample.reason, `link reason ${sample.name}`);
  }
  assert.ok(golden.linkLayout.length >= 5);
  for (const sample of golden.linkLayout) {
    const layout = classifyLinkLayout(sample.text);
    assert.equal(layout.label, sample.label, `link layout ${sample.name}`);
    assert.ok(Math.abs(layout.confidence - sample.confidence) < 0.002, `link layout confidence ${sample.name}`);
    assert.equal(layout.reason, sample.reason, `link layout reason ${sample.name}`);
  }
  assert.ok(golden.titles.length >= 4);
  for (const sample of golden.titles) {
    assert.equal(conciseTitle(sample.input), sample.expected, `concise title ${sample.name}`);
  }
  assert.ok(golden.progressStages.length >= 4);
  for (const sample of golden.progressStages) {
    const stage = classifyProgressStage(sample.text);
    assert.equal(stage.label, sample.label, `progress stage ${sample.name}`);
    assert.ok(Math.abs(stage.confidence - sample.confidence) < 0.002, `progress confidence ${sample.name}`);
    assert.equal(stage.reason, sample.reason, `progress reason ${sample.name}`);
  }
  assert.ok(golden.tableLayout.length >= 5);
  for (const sample of golden.tableLayout) {
    const layout = classifyTableLayout(sample.text);
    assert.equal(layout.label, sample.label, `table layout ${sample.name}`);
    assert.ok(Math.abs(layout.confidence - sample.confidence) < 0.002, `table layout confidence ${sample.name}`);
    assert.equal(layout.reason, sample.reason, `table layout reason ${sample.name}`);
  }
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

test('link permission policy separates public and restricted links', () => {
  assert.equal(classifyLinkPermission('https://example.com/docs').label, 'public');
  assert.equal(classifyLinkPermission('[guide](https://docs.rs/tokio/latest/tokio/)').label, 'public');
  assert.equal(classifyLinkPermission('https://code.byted.org/tide/stream_engine/merge_requests/3283').label, 'restricted');
  assert.equal(classifyLinkPermission('- MR：https://github.com/acme/repo/pull/12').label, 'restricted');
  assert.equal(classifyLinkPermission('http://10.24.1.5:8080/metrics').label, 'restricted');
  assert.equal(classifyLinkPermission('http://localhost:9090/debug').label, 'restricted');
  assert.equal(classifyLinkPermission('https://gitlab.internal/team/repo').label, 'restricted');
  assert.equal(classifyLinkPermission('https://notgithub.com/page').label, 'public');
  assert.equal(classifyLinkPermission('no link here').label, 'restricted');
});

test('link layout policy keeps text and button on one inline row', () => {
  assert.equal(classifyLinkLayout('- velox_stream MR：[https://code.byted.org/x](https://code.byted.org/x)').label, 'inline_compact');
  assert.equal(classifyLinkLayout('详见 https://example.com/status 与详细说明。').label, 'inline_compact');
  assert.equal(classifyLinkLayout('https://example.com/docs').label, 'standalone');
  assert.equal(classifyLinkLayout('[查看 MR !1](https://code.byted.org/x)').label, 'standalone');
  assert.equal(classifyLinkLayout('- [https://example.com/docs](https://example.com/docs)').label, 'standalone');
});

test('concise title policy compresses long lead sentences and keeps headings', () => {
  assert.equal(conciseTitle('已完成修正，按 Velox 路线重新实现并验证，代码、lint、TLA、CF、MR 和 nmem 记忆均已处理；'), '按 Velox 路线重新实现并验证');
  assert.equal(conciseTitle('# 渲染修复验收'), '渲染修复验收');
  assert.equal(conciseTitle('**归因结论**'), '归因结论');
  assert.ok([...conciseTitle('评估结论：该函数适合做成 标准内置 UDF，不适合做成插件 UDF。')].length <= 24);
  const mixed = conciseTitle('已完成并上线到 d2：CF products 通知增强、失败自动 handoff、Kache 复用与回收；v23 迁移评估结论和方案见末尾，需要你确认后再动生产。');
  assert.ok(mixed.includes('通知增强'), mixed);
  assert.ok(!mixed.endsWith('通'), mixed);
});


test('progress stage policy reads actual tool detail', () => {
  assert.equal(classifyProgressStage('bash · cd flowkit && rg -n falcon src').label, 'research');
  assert.equal(classifyProgressStage('nmem_memory_search · query').label, 'research');
  assert.equal(classifyProgressStage('edit · src/render.rs').label, 'modify');
  assert.equal(classifyProgressStage('bash · cargo test --offline --locked').label, 'verify');
  assert.equal(classifyProgressStage('bash · ssh d2 hostname').label, 'other');
});


test('table layout policy keeps headers in-grid and avoids wide ambiguity', () => {
  assert.equal(classifyTableLayout('| 对象 | 观测结果 |\n| --- | --- |\n| x | y |').label, 'kv_rows');
  assert.equal(classifyTableLayout('| a | b | c | d |\n| --- | --- | --- | --- |\n| 1 | 2 | 3 | 4 |').label, 'native_table');
  assert.equal(classifyTableLayout('| a | b | c | d | e |\n| --- | --- | --- | --- | --- |\n| 1 | 2 | 3 | 4 | 5 |').label, 'row_cards');
  assert.equal(classifyTableLayout('prose only').label, 'fallback_markdown');
});
