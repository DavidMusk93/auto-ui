#!/usr/bin/env node
// Regenerate tests/golden.json from the built TypeScript runtime.
// Usage: npm run golden (or node train/make-golden.mjs)
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const core = await import(pathToFileURL(join(root, 'dist', 'auto-ui-core.js')).href);
const features = await import(pathToFileURL(join(root, 'dist', 'auto-ui-features.js')).href);
const { classifyAutoUiBlock, classifyCodeLanguage, classifyLinkPermission, classifyLinkLayout, classifyProgressStage, classifyTableLayout, classifyPresentation, conciseTitle, sanitizeAutoUiText } = core;
const { extractAutoUiFeatures } = features;

const samples = [
  ['prose', 'The gateway keeps stale frames until the next commit lands and the queue drains.'],
  ['prose_zh', '网关保留过期帧，直到下一次提交落地，队列排空之后。'],
  ['table', '| check | result |\n| --- | --- |\n| lag | 0 |\n| errors | 0 |'],
  ['table_align', '| name | value | note |\n|:---|---:|:---|\n| job 1 | 12 | ok |\n| job 2 | 24 | ok |'],
  ['code_rust', 'fn main() {\n    let value = 42;\n    println!("{value}");\n}'],
  ['code_py', 'def check(items):\n    return [x for x in items if x > 2]'],
  ['code_js', 'const rows = items.map((item) => item.id);\nexport function run() { return rows; }'],
  ['code_c', '#include <stdio.h>\nint main(void) { printf("hi\\n"); return 0; }'],
  ['code_go', 'package main\nfunc main() { fmt.Println("hi") }'],
  ['code_sh', '#!/bin/bash\nset -e\necho "hello ${NAME}"'],
  ['code_sql', 'SELECT id, name FROM jobs WHERE state = "ready" ORDER BY id LIMIT 10;'],
  ['code_tla', 'MODULE Counter\nEXTENDS Naturals\nVARIABLES x\nInit == x = 0'],
  ['code_html', '<div class="card"><span>hello</span></div>'],
  ['code_java', 'public class Main { public static void main(String[] args) { System.out.println("hi"); } }'],
  ['code_java_override', '@Override\npublic void run() {\n    System.out.println("ok");\n}'],
  ['code_java_list', 'import java.util.List;\npublic class Main { List<String> rows = new ArrayList<>(); }'],
  ['code_js_import', "import { readFileSync } from 'node:fs';\nexport async function run() { return await Promise.resolve(1); }"],
  ['code_py_class', 'class Worker:\n    def run(self):\n        return None'],
  ['diff', 'diff --git a/src/main.rs b/src/main.rs\n--- a/src/main.rs\n+++ b/src/main.rs\n@@ -1,2 +1,2 @@\n-old line\n+new line'],
  ['log', '2026-12-27 12:00:01 INFO job 30249 started\n2026-12-27 12:00:02 WARN latency high\n2026-12-27 12:00:03 ERROR timeout'],
  ['diagram', '┌──────────────┐\n│ Lark event   │\n└──────┬───────┘\n       │\n       ▼\n┌──────────────┐\n│ gateway      │\n└──────────────┘'],
  ['kv', 'chat_id: oc_123\nbackend: pi\nstate: ready\nmessage_id: om_456'],
  ['checklist', '- [x] verify job 30249\n- [ ] collect logs\n- [x] report back'],
  ['checklist_glyph', '✓ 完成步骤一\n○ 继续观察\n✓ 已复核结果'],
  ['callout', '> Note: this change needs confirmation\n> Do not proceed without approval.'],
  ['chart_data', '{"series": [1, 2, 3], "values": [10, 20, 30], "labels": ["a", "b", "c"]}'],
  ['chart_csv', 'time,latency\n12:00,12\n12:01,18\n12:02,15'],
  ['json', '{\n  "chat_id": "oc_123",\n  "backend": "pi",\n  "state": "ready"\n}'],
  ['json_array', '[\n  {"id": 1, "ok": true},\n  {"id": 2, "ok": false}\n]'],
  ['trace_noise', '[12:00:01] • progress 10%\n[12:00:02] • progress 20%\n[12:00:03] • progress 30%\n[12:00:04] • progress 40%'],
  ['shell_log', '$ cargo test --offline --locked\nCompiling lark-agent v0.2.0\nFinished `test` profile'],
  ['plain_list', '- 第一点关于消费延迟\n- 第二点需要继续观察\n- 第三点已经验证'],
  ['mixed_sentence', 'This is a prose block with **bold** and `code` tokens.\nSecond prose line here.'],
  ['ansi_sanitize', '\u001b[31mred\u001b[0m\u200b text\r\nline2  \n\n\n\nline3'],
];
const golden = samples.map(([name, text]) => {
  const b = classifyAutoUiBlock(text);
  const l = classifyCodeLanguage(text);
  return {
    name,
    text,
    features: extractAutoUiFeatures(text),
    block: { label: b.label, confidence: b.confidence, margin: b.margin, entropy: b.entropy },
    lang: { label: l.lang, confidence: l.confidence, margin: l.margin, entropy: l.entropy },
  };
});
const linkSamples = [
  ['link_public_https', 'https://example.com/docs/guide'],
  ['link_public_md', '[open docs](https://docs.rs/tokio/latest/tokio/)'],
  ['link_public_subdomain', 'https://blog.rust-lang.org/2026/01/01/release.html'],
  ['link_restricted_code', 'https://code.byted.org/tide/stream_engine/merge_requests/3283'],
  ['link_restricted_md_bullet', '- MR：https://github.com/acme/repo/pull/12'],
  ['link_restricted_internal', 'https://grafana.corp/d/abc/overview'],
  ['link_restricted_ip', 'http://10.24.1.5:8080/metrics'],
  ['link_restricted_localhost', 'http://localhost:9090/debug'],
  ['link_restricted_private_ip', 'http://172.16.5.9/api/v1'],
  ['link_restricted_angle', '<https://gitlab.com/team/project/-/merge_requests/8>'],
  ['link_public_uppercase', 'HTTPS://EXAMPLE.COM/STATUS'],
  ['link_restricted_suffix_spoof', 'https://notgithub.com/page'],
];
const links = linkSamples.map(([name, text]) => {
  const p = classifyLinkPermission(text);
  return { name, text, label: p.label, confidence: p.confidence, margin: p.margin, reason: p.reason };
});
const linkLayoutSamples = [
  ['inline_bullet', '- velox_stream MR：[https://code.byted.org/tide/stream_engine/merge_requests/3283](https://code.byted.org/tide/stream_engine/merge_requests/3283)'],
  ['inline_prose', '详见 https://example.com/status 与详细说明。'],
  ['standalone_md', '[查看 MR !3283](https://code.byted.org/x)'],
  ['standalone_url', 'https://example.com/docs'],
  ['standalone_bullet', '- [https://example.com/docs](https://example.com/docs)'],
  ['inline_colon', '文档：<https://docs.rs/tokio>'],
];
const linkLayout = linkLayoutSamples.map(([name, text]) => {
  const p = classifyLinkLayout(text);
  return { name, text, label: p.label, confidence: p.confidence, margin: p.margin, reason: p.reason };
});
const titleSamples = [
  ['actual_report_lead', '已完成修正，按 Velox 路线重新实现并验证，代码、lint、TLA、CF、MR 和 nmem 记忆均已处理；'],
  ['explicit_heading', '# 渲染修复验收'],
  ['bold_lead', '**归因结论**'],
  ['evaluation_label', '评估结论：该函数适合做成 标准内置 UDF，不适合做成插件 UDF。'],
  ['english_long', 'Fix link button layout so it follows text without wrapping and keep compact spacing.'],
];
const titles = titleSamples.map(([name, input]) => ({ name, input, expected: conciseTitle(input) }));
const progressSamples = [
  ['research_rg', 'bash · cd flowkit && rg -n "falcon|prometheus" src docs'],
  ['research_nmem', 'nmem_memory_search · query 权限'],
  ['modify_edit', 'edit · src/render.rs'],
  ['modify_shell', "bash · cat > .tmp/out.txt <<'EOF'"],
  ['verify_cargo', 'bash · cargo test --offline --locked'],
  ['verify_bench', 'bash · ./cf_run.sh abc test_udfs'],
  ['other_remote', 'bash · ssh d2 hostname'],
];
const progressStages = progressSamples.map(([name, text]) => {
  const p = classifyProgressStage(text);
  return { name, text, label: p.label, confidence: p.confidence, margin: p.margin, reason: p.reason };
});
const tableLayoutSamples = [
  ['kv_two_cols', '| 对象 | 观测结果 |\n| --- | --- |\n| Job 148 | 52/52 workers |'],
  ['native_three_cols', '| 场景 | Base | Delta |\n| --- | --- | --- |\n| a | 1s | 2s |'],
  ['native_four_cols', '| 场景 | Base | Delta | 结果 |\n| --- | --- | --- | --- |\n| a | 1s | 2s | ok |'],
  ['row_cards_five_cols', '| A | B | C | D | E |\n| --- | --- | --- | --- | --- |\n| 1 | 2 | 3 | 4 | 5 |'],
  ['row_cards_seven_cols', '| A | B | C | D | E | F | G |\n| --- | --- | --- | --- | --- | --- | --- |\n| 1 | 2 | 3 | 4 | 5 | 6 | 7 |'],
  ['fallback_no_table', 'plain prose, no pipes'],
];
const tableLayout = tableLayoutSamples.map(([name, text]) => {
  const p = classifyTableLayout(text);
  return { name, text, label: p.label, confidence: p.confidence, margin: p.margin, reason: p.reason };
});
const presentationSamples = [
  ['presentation_lead', '结论\n已完成核心改动，摘要与交付结果如下。'],
  ['presentation_risk', '风险与回滚\n严重：旧队列阻塞导致写入失败，需立即回滚。'],
  ['presentation_benefit', '收益\n延迟下降 35%，吞吐提升 20%，收益明显。'],
  ['presentation_metric', '指标\n| 项 | 值 |\n| --- | --- |\n| p99 | 12% |'],
  ['presentation_verification', '验证\n- cargo test 13/13 passed\n- readback 校验通过'],
  ['presentation_action', '下一步\n- 请确认是否回滚\n- 跟进剩余待办与后续行动'],
  ['presentation_detail', '详情\n背景说明与参考文档，变更历史记录如下。'],
];
const presentation = presentationSamples.map(([name, text]) => {
  const p = classifyPresentation(text);
  return { name, text, label: p.label, confidence: p.confidence, margin: p.margin, reason: p.reason };
});
const payload = {
  source: 'auto-ui',
  samples: golden,
  links,
  linkLayout,
  titles,
  progressStages,
  tableLayout,
  presentation,
  sanitize: sanitizeAutoUiText(samples[samples.length - 1][1]),
};
writeFileSync(join(root, 'tests', 'golden.json'), JSON.stringify(payload, null, 1) + '\n');
console.log(`updated tests/golden.json (${golden.length} samples)`);
