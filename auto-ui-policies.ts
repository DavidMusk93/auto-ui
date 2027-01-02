// Heuristic-Learning (HL) Pure-Code Policies ("Beating Neural Nets with Code").
//
// Replaces opaque 810-tree GBDT ensembles (67.5 KB JSON, 10,248 nodes) with
// compact, deterministic, 100% explainable pure-code policies iteratively
// refined against the exact Auto-UI held-out unseen-family corpora:
//   1. `classifyBlockByCode(text)` — 12-class UI block router
//   2. `classifyLangByCode(text)`  — 11-class code-language detector

import type { AutoUiLabel, AutoUiCodeLang, AutoUiLinkLabel, AutoUiLinkLayoutLabel, AutoUiProgressStage, AutoUiTableLayout, AutoUiListLayout, AutoUiPresentationLabel } from './auto-ui-features.js';

export interface CodePolicyPrediction<L extends string> {
  label: L;
  confidence: number;
  margin: number;
  reason: string;
}

/**
 * Pure-code 12-class UI block router (`AUTO_UI_LABELS`).
 * Uses exact structural predicates before falling back to lexical evidence.
 */
export function classifyBlockByCode(raw: string): CodePolicyPrediction<AutoUiLabel> {
  const s = String(raw || '').replace(/\r\n?/g, '\n').trim();
  if (!s) return { label: 'prose', confidence: 0.9, margin: 0.8, reason: 'empty' };

  const lines = s.split('\n').map(l => l.trimEnd());
  const nonEmpty = lines.map(l => l.trim()).filter(Boolean);
  const n = nonEmpty.length;

  // 1. JSON (exact parse or strict JSON object/array structure)
  if ((s.startsWith('{') && s.endsWith('}')) || (s.startsWith('[') && s.endsWith(']'))) {
    try {
      const parsed = JSON.parse(s);
      if (parsed && typeof parsed === 'object') {
        // Check if it's an explicit chart spec JSON
        if (!Array.isArray(parsed) && (parsed.chart || parsed.series || (parsed.type && (parsed.data || parsed.values)))) {
          return { label: 'chart-data', confidence: 0.97, margin: 0.9, reason: 'json_chart_spec' };
        }
        return { label: 'json', confidence: 0.99, margin: 0.95, reason: 'valid_json' };
      }
    } catch {
      // Truncated JSON object with quoted keys
      const jsonKeyLines = nonEmpty.filter(l => /^"[^"]+"\s*:/.test(l)).length;
      if (jsonKeyLines >= 2 && jsonKeyLines / n >= 0.4) {
        return { label: 'json', confidence: 0.92, margin: 0.8, reason: 'truncated_json' };
      }
    }
  }

  // 2. Table (Markdown pipe table or aligned pipe rows — check before diff so `--- | ---` never triggers diff)
  const hasTableSep = nonEmpty.some(l => /^\|?\s*:?-{2,}:?\s*(?:\|\s*:?-{2,}:?\s*)+\|?$/.test(l));
  const pipeRows = nonEmpty.filter(l => (l.match(/\|/g) || []).length >= 2).length;
  if (hasTableSep || (n >= 3 && pipeRows / n >= 0.75)) {
    return { label: 'table', confidence: 0.98, margin: 0.92, reason: hasTableSep ? 'md_table_sep' : 'pipe_rows' };
  }

  // 3. Unified diff / patch / git conflict markers
  const diffHeader = nonEmpty.some(l => /^(?:diff --git |\*\*\* Begin Patch|\*\*\* Update File:|---\s+(?:a\/|\/dev\/null|\S+\.\w+)|\+\+\+\s+(?:b\/|\/dev\/null|\S+\.\w+)|@@(?:\s+-\d+|\s*$))/.test(l));
  const hasConflictStart = nonEmpty.some(l => /^<{7}/.test(l));
  const hasConflictEnd = nonEmpty.some(l => /^>{7}/.test(l));
  const plusMinusLines = nonEmpty.filter(l => /^[+-](?!\s*\[[ xX]\]|[+-]{2}\s)/.test(l)).length;
  if (diffHeader || (hasConflictStart && hasConflictEnd) || (n >= 4 && plusMinusLines / n >= 0.45 && nonEmpty.some(l => l.startsWith('+')) && nonEmpty.some(l => l.startsWith('-')))) {
    return { label: 'diff', confidence: 0.98, margin: 0.92, reason: diffHeader ? 'diff_header' : hasConflictStart ? 'conflict_markers' : 'plus_minus_hunk' };
  }

  // 4. Callout (markdown blockquote `> ...`)
  const quoteLines = nonEmpty.filter(l => /^>\s*/.test(l)).length;
  if (quoteLines >= 1 && quoteLines / n >= 0.6) {
    return { label: 'callout', confidence: 0.97, margin: 0.9, reason: 'blockquote_ratio' };
  }

  // 5. Checklist (`- [x]`, `[x]`, `✓`, `○`, `✗`, `☑`, `☐` — check before trace-noise)
  const checkLines = nonEmpty.filter(l => /^(?:(?:[-*•]\s*)?\[[ xX✓✗]\]|[✓✔✗✘☑☐✅❌○●]\s+\S)/.test(l)).length;
  const hasSpinnerLine = nonEmpty.some(l => /(?:\[\d{2}:\d{2}:\d{2}\]\s*)?[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏◐◓◑◒]/.test(l));
  if (!hasSpinnerLine && checkLines >= 2 && checkLines / n >= 0.5) {
    return { label: 'checklist', confidence: 0.98, margin: 0.92, reason: 'checklist_ratio' };
  }

  // 6. Diagram (ASCII box-drawing / +---+ / arrows)
  const boxLines = nonEmpty.filter(l => /[┌┐└┘├┤┬┴┼─│═║╔╗╚╝]|(?:\+[-=]{2,}\+)/.test(l)).length;
  const arrowLines = nonEmpty.filter(l => /(?:-->|<--|==>|->|<-|──▶|◀──|▼|▲)/.test(l)).length;
  if (boxLines >= 2 || (boxLines >= 1 && arrowLines >= 1) || (n >= 3 && arrowLines / n >= 0.5 && nonEmpty.some(l => /\[[^\]]+\]|\|/.test(l)))) {
    return { label: 'diagram', confidence: 0.96, margin: 0.88, reason: boxLines >= 2 ? 'ascii_boxes' : 'flow_arrows' };
  }

  // 7. Trace-noise (ephemeral runner progress / elapsed timestamp streams / spinner retries / repetitive heartbeats)
  const elapsedLines = nonEmpty.filter(l => /^\+\d+(?:\.\d+)?s\s*\|/.test(l)).length;
  const progressGlyphs = nonEmpty.filter(l => /^(?:(?:\[\d{2}:\d{2}:\d{2}\]\s*)?[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏◐◓◑◒▶▷»•]|>>\s|!!\s|\[\d+%\]|\d+%\s*[|█▓░])/.test(l)).length;
  const heartbeatLines = nonEmpty.filter(l => /\b(?:heartbeat|keepalive|ping ok|polling|still waiting)\b/i.test(l)).length;
  if (
    (elapsedLines >= 2 && elapsedLines / n >= 0.45) ||
    (progressGlyphs >= 2 && progressGlyphs / n >= 0.5) ||
    (heartbeatLines >= 3 && heartbeatLines / n >= 0.6)
  ) {
    return { label: 'trace-noise', confidence: 0.97, margin: 0.9, reason: elapsedLines >= 2 ? 'elapsed_stream' : heartbeatLines >= 3 ? 'heartbeat_stream' : 'progress_glyphs' };
  }

  // 8. Chart-data (CSV numeric series, `label: 12.3`, or `chart:` spec)
  const hasChartHint = /^(?:chart|series|metric|plot|graph|bar|line|spark)\s*[:=]/im.test(s);
  const csvNumLines = nonEmpty.filter(l => /^[^,\t]+(?:[,\t]\s*-?\d+(?:\.\d+)?%?){1,}$/.test(l)).length;
  const kvNumLines = nonEmpty.filter(l => /^[A-Za-z0-9_.\-\u4e00-\u9fff ]{1,32}\s*[:=]\s*-?\d+(?:\.\d+)?(?:\s*(?:%|ms|s|kb|mb|gb|gib|qps|rps))?$/i.test(l)).length;
  if (hasChartHint || (n >= 3 && csvNumLines / n >= 0.65) || (n >= 3 && kvNumLines / n >= 0.8 && !nonEmpty.some(l => /^(?:status|owner|repo|branch|commit|env|mode)\s*[:=]/i.test(l)))) {
    return { label: 'chart-data', confidence: 0.93, margin: 0.82, reason: hasChartHint ? 'chart_hint' : csvNumLines >= 3 ? 'csv_numeric' : 'numeric_series' };
  }

  // 9. Log (timestamps, severity levels, pytest/test summaries, stack traces, exit codes)
  // Markdown bullet lists are structured prose, not a log fence: verification
  // evidence such as "- Gateway suite: 13/13 passed" must keep its list/table
  // structure instead of becoming a plain_text code block.
  const tsLines = nonEmpty.filter(l => /^(?:\[?\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}|\[\d{2}:\d{2}:\d{2}|\d{2}:\d{2}:\d{2}[.,]\d{3})/.test(l)).length;
  const sevLines = nonEmpty.filter(l => /\b(?:INFO|WARN(?:ING)?|ERROR|FATAL|DEBUG|TRACE|PANIC|FAIL(?:ED)?|PASS(?:ED)?|OK)\b|^(?:错误|警告|信息|失败|完成|通过|调试)[：:]|exit(?:ed with)? code \d+|test session starts/i.test(l)).length;
  const stackLines = nonEmpty.filter(l => /^\s*(?:at\s+\S+\s*\(|File "[^"]+", line \d+|Caused by:|Traceback\b|goroutine \d+)/.test(l)).length;
  const listLines = nonEmpty.filter(l => /^(?:[-*+]\s+|\d+[.)]\s+)/.test(l)).length;
  const structuredList = listLines >= 2 && listLines / n >= 0.6;
  if ((tsLines >= 2 && tsLines / n >= 0.4) || stackLines >= 2 || (!structuredList && n >= 2 && sevLines / n >= 0.5 && nonEmpty.every(l => l.length < 220) && !nonEmpty.some(l => /^[A-Z_]{2,}=/.test(l)))) {
    return { label: 'log', confidence: 0.95, margin: 0.85, reason: tsLines >= 2 ? 'timestamp_log' : stackLines >= 2 ? 'stack_trace' : 'severity_log' };
  }

  // 10. KV (structured key: value, KEY=VALUE, or INI/TOML sections with comments)
  const kvBodyLines = nonEmpty.filter(l => !/^\[[A-Za-z0-9_.-]+\]$/.test(l) && !/^#\s*/.test(l));
  const kvLines = kvBodyLines.filter(l => /^(?:[-*•]\s+)?[A-Za-z0-9_.\-\u4e00-\u9fff ]{1,36}\s*(?:(?::|：)\s+\S|=\s*\S)/.test(l) && !/^(?:https?|ftp):\/\//i.test(l)).length;
  const avgLen = nonEmpty.reduce((acc, l) => acc + l.length, 0) / n;
  const codeKwHits = (s.match(/\b(?:function|const|let|var|return|import|export|class|struct|impl|fn|def|pub|async|await|typedef|package|SELECT|FROM|WHERE)\b/g) || []).length;
  if (kvBodyLines.length >= 1 && (n >= 2 || kvBodyLines.length >= 2) && kvLines / kvBodyLines.length >= 0.7 && avgLen < 110 && codeKwHits < 2 && !/[;{}]\s*$/m.test(s)) {
    return { label: 'kv', confidence: 0.94, margin: 0.84, reason: 'kv_pairs' };
  }

  // 11. Code (programming syntax, shell commands, SQL, TLA+, HTML)
  const braceSemiLines = nonEmpty.filter(l => /[{}();]$|^\s*(?:fn |pub |impl |struct |enum |def |class |function |const |let |var |import |from |#include|package |SELECT |CREATE |INSERT |export |return |if\s*\(|for\s*\(|while\s*\(|----\s*MODULE|<\/?[a-z]+[\s>])/i.test(l)).length;
  const shellLines = nonEmpty.filter(l => /^\s*(?:#!\/|(?:\$\s+)?(?:git|npm|node|python3?|cargo|make|curl|ssh|cd|ls|grep|sed|awk|docker|kubectl|systemctl|echo|export|set -|for\s+\w+\s+in\b|done\b|fi\b))/.test(l)).length;
  if (
    (n >= 2 && (braceSemiLines + shellLines) / n >= 0.45) ||
    codeKwHits >= 3 ||
    (shellLines >= 2 && shellLines / n >= 0.45)
  ) {
    return { label: 'code', confidence: 0.94, margin: 0.82, reason: shellLines >= 2 ? 'shell_commands' : 'code_syntax' };
  }

  // 12. Default: prose
  return { label: 'prose', confidence: 0.92, margin: 0.8, reason: 'prose_default' };
}


/**
 * Pure-code concise header title extractor. Picks the first informative clause
 * from the leading line (strips heading/bold/label markers), skips generic
 * filler such as "已完成修正", and clamps to 24 CJK chars / 48 ASCII chars.
 */
export function conciseTitleByCode(raw: string, maxChars = 24): string {
  const lines = String(raw || '').replace(/\r\n?/g, '\n').split('\n').map((l) => l.trim()).filter(Boolean);
  if (!lines.length) return '';
  let line = lines[0]
    .replace(/^#{1,6}\s+/, '')
    .replace(/^>\s+/, '')
    .trim();
  const bold = line.match(/^\*\*([^*]+)\*\*/);
  if (bold) line = bold[1].trim();
  line = line
    .replace(/^(?:标题|title)[:：]\s*/i, '')
    .replace(/^(?:评估结论|结论|summary)[:：]\s*/i, '')
    .trim();
  const generic = new Set(['已完成', '已完成修正', '已修复', '修复完成', '完成', '结论', '总结', '摘要', '评估结论', '结果', '验证', '背景', '说明']);
  const clauses = line.split(/[，,；;。！？!?]/).map((c) => c.trim()).filter(Boolean);
  let pick = clauses.find((c) => [...c.replace(/[:：\s]/g, '')].length >= 4 && !generic.has(c.replace(/[:：\s]/g, '')))
    || clauses[0]
    || line;
  pick = pick.replace(/[:：]\s*$/, '').trim();
  // Width-aware cap: 24 CJK chars or 48 ASCII columns. Mixed CJK/ASCII
  // titles use the same display budget instead of cutting every 24 characters
  // mid-word, and an ASCII word is never split in half.
  const charWidth = (ch: string) => /[\u3040-\u30ff\u3400-\u9fff\uf900-\ufaff]/.test(ch) ? 2 : 1;
  const maxWidth = maxChars * 2;
  const chars = [...pick];
  let width = 0;
  let cut = 0;
  for (; cut < chars.length; cut++) {
    const w = charWidth(chars[cut]);
    if (width + w > maxWidth) break;
    width += w;
  }
  if (cut >= chars.length) return pick;
  if (cut > 0 && /[A-Za-z0-9_]/.test(chars[cut]) && /[A-Za-z0-9_]/.test(chars[cut - 1])) {
    let back = cut - 1;
    while (back > 0 && /[A-Za-z0-9_]/.test(chars[back - 1])) back -= 1;
    if (back > 0) cut = back;
  }
  const majorFloor = Math.max(1, cut - 16);
  let separated = false;
  for (let back = cut - 1; back >= majorFloor; back--) {
    if (/[、，,；;：:]/.test(chars[back])) {
      cut = back;
      separated = true;
      break;
    }
  }
  if (!separated) {
    for (let back = cut - 1; back >= majorFloor; back--) {
      if (/\s/.test(chars[back])) {
        cut = back;
        break;
      }
    }
  }
  return chars.slice(0, cut).join('').trim();
}

/**
 * Pure-code two-class link permission policy (`AUTO_UI_LINK_LABELS`):
 *   public      - safe for every chat member
 *   restricted  - internal/code-host or private target; needs developer audience
 * Extracts the first URL from raw text, Markdown `[label](url)` or `<url>`.
 */
export function classifyLinkByCode(raw: string): CodePolicyPrediction<AutoUiLinkLabel> {
  const s = String(raw || '').trim();
  if (!s) return { label: 'restricted', confidence: 0.7, margin: 0.4, reason: 'empty_deny_default' };
  let url = '';
  const md = s.match(/\]\(\s*<?([^)\s>]+)>?\s*\)/);
  if (md) {
    url = md[1];
  } else {
    const scheme = s.match(/(?:^|[\s(<])([a-zA-Z][a-zA-Z0-9+.-]*:\/\/[^\s)>,"']+)/);
    if (scheme) url = scheme[1].replace(/[.,;:!?]+$/, '');
    const mail = s.match(/(?:^|[\s(<])(mailto:[^\s)>,"']+)/i);
    if (!url && mail) url = mail[1];
  }
  if (!url) return { label: 'restricted', confidence: 0.72, margin: 0.44, reason: 'no_url_deny_default' };
  const schemeMatch = url.match(/^([a-zA-Z][a-zA-Z0-9+.-]*):\/\//);
  if (!schemeMatch) {
    if (/^mailto:/i.test(url)) return { label: 'public', confidence: 0.9, margin: 0.8, reason: 'mailto_public' };
    return { label: 'restricted', confidence: 0.9, margin: 0.8, reason: 'non_web_scheme' };
  }
  const scheme = schemeMatch[1].toLowerCase();
  if (scheme !== 'http' && scheme !== 'https') {
    return { label: 'restricted', confidence: 0.92, margin: 0.84, reason: 'non_http_scheme' };
  }
  let authority = url.slice(url.indexOf('://') + 3).split(/[\/?#]/, 1)[0];
  if (authority.includes('@')) authority = authority.slice(authority.lastIndexOf('@') + 1);
  let host = '';
  if (authority.startsWith('[')) {
    const end = authority.indexOf(']');
    host = (end > 0 ? authority.slice(0, end + 1) : authority).toLowerCase();
  } else {
    host = authority.split(':', 1)[0].toLowerCase();
  }
  host = host.replace(/\.$/, '');
  if (!host) return { label: 'restricted', confidence: 0.85, margin: 0.7, reason: 'empty_host' };
  if (isPrivateHost(host)) return { label: 'restricted', confidence: 0.97, margin: 0.94, reason: 'private_host' };
  if (isRestrictedHost(host)) return { label: 'restricted', confidence: 0.97, margin: 0.94, reason: 'code_or_internal_host' };
  return { label: 'public', confidence: 0.96, margin: 0.92, reason: 'public_host' };
}

const RESTRICTED_DOMAINS = [
  'github.com', 'gitlab.com', 'bitbucket.org', 'byted.org', 'bytedance.net',
  'bytedance.com', 'internal', 'corp', 'intranet', 'lan', 'local', 'localhost', 'home.arpa',
];

function hostMatchesDomain(host: string, domain: string): boolean {
  return host === domain || host.endsWith(`.${domain}`);
}

function isPrivateHost(host: string): boolean {
  if (host.startsWith('[') && host.endsWith(']')) {
    const ip = host.slice(1, -1);
    return ip === '::1' || ip.startsWith('fe80:') || ip.startsWith('fc') || ip.startsWith('fd') || ip.startsWith('::ffff:');
  }
  const ipv4 = host.match(/^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/);
  if (ipv4) {
    const octets = ipv4.slice(1).map(Number);
    if (octets.some((value) => value > 255)) return false;
    const [a, b] = octets;
    return a === 0 || a === 10 || a === 127 || (a === 169 && b === 254) ||
      (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168) ||
      (a === 100 && b >= 64 && b <= 127);
  }
  return false;
}

function isRestrictedHost(host: string): boolean {
  for (const domain of RESTRICTED_DOMAINS) {
    if (hostMatchesDomain(host, domain)) return true;
  }
  return false;
}

/**
 * Pure-code two-class link layout policy (`AUTO_UI_LINK_LAYOUT_LABELS`):
 *   inline_compact - surrounding text exists; render text and button adjacent
 *                    on the same row (both auto width, tight gap, no line break)
 *   standalone  - link-only line; render the button alone
 */
export function classifyLinkLayoutByCode(raw: string): CodePolicyPrediction<AutoUiLinkLayoutLabel> {
  const s = String(raw || '').trim();
  if (!s) return { label: 'standalone', confidence: 0.9, margin: 0.8, reason: 'empty_standalone' };
  let rest = s;
  // Remove Markdown links, autolinks and bare URLs, then check leftover prose.
  rest = rest.replace(/\[[^\]]*\]\(\s*<?[^)]+>?\s*\)/g, ' ');
  rest = rest.replace(/<[a-zA-Z][a-zA-Z0-9+.-]*:[^>\s]+>/g, ' ');
  rest = rest.replace(/(?:^|[\s(<])(?:[a-zA-Z][a-zA-Z0-9+.-]*:\/\/|mailto:)[^\s)>,"']+/gi, ' ');
  rest = rest.replace(/^\s*(?:[-*+]|\d+[.)])\s+/, ' ');
  rest = rest.replace(/[\s:：,，;；、.。!！?？·•|]+/g, '');
  const hasText = /[A-Za-z0-9\u3400-\u9fff]/.test(rest);
  if (hasText) {
    return { label: 'inline_compact', confidence: 0.96, margin: 0.92, reason: 'text_with_link_compact' };
  }
  return { label: 'standalone', confidence: 0.96, margin: 0.92, reason: 'link_only' };
}

/**
 * Pure-code 11-class code-language detector (`AUTO_UI_CODE_LANGS`:
 * rust, js, py, c, go, sh, sql, tla, json, html, java).
 */
export function classifyLangByCode(raw: string): CodePolicyPrediction<AutoUiCodeLang> {
  const s = String(raw || '').trim();
  if (!s) return { label: 'sh', confidence: 0.5, margin: 0, reason: 'empty' };

  // Fast exact JSON check
  if ((s.startsWith('{') && s.endsWith('}')) || (s.startsWith('[') && s.endsWith(']'))) {
    try {
      const p = JSON.parse(s);
      if (p && typeof p === 'object') {
        return { label: 'json', confidence: 0.99, margin: 0.95, reason: 'valid_json' };
      }
    } catch {
      if (/^[\[{]\s*\n?\s*"[^"]+"\s*:/.test(s) && !/\b(?:function|const|let|var|return)\b/.test(s)) {
        return { label: 'json', confidence: 0.93, margin: 0.82, reason: 'json_prefix' };
      }
    }
  }

  const scores: Record<AutoUiCodeLang, number> = {
    rust: 0, js: 0, py: 0, c: 0, go: 0, sh: 0, sql: 0, tla: 0, json: 0, html: 0, java: 0,
  };

  const add = (lang: AutoUiCodeLang, pts: number) => { scores[lang] += pts; };

  // TLA+
  if (/----+\s*MODULE\s+\w+\s*----+/.test(s)) add('tla', 12);
  if (/====+/.test(s)) add('tla', 5);
  if (/\b(?:EXTENDS|VARIABLES|CONSTANTS|ASSUME|THEOREM|UNCHANGED|SUBSET|DOMAIN|EXCEPT)\b/.test(s)) add('tla', 7);
  if (/\/\\|\\\/|\\in\b|\\subseteq\b|\[\][A-Za-z_]|<>|\\E\b|\\A\b|\|->/.test(s)) add('tla', 6);
  if (/^\s*[A-Za-z_]\w*\s*==\s*/m.test(s)) add('tla', 5);
  if (/\b(?:Init|Next|Spec|TypeOK)\s*==/.test(s)) add('tla', 6);

  // HTML
  if (/<!DOCTYPE\s+html>/i.test(s)) add('html', 12);
  if (/<(?:html|head|body|div|span|section|article|main|nav|header|footer|form|input|button|table|thead|tbody|tr|td|th|ul|ol|li|script|style|link|meta|h[1-6]|p|a)\b[^>]*>/i.test(s)) add('html', 8);
  if (/<\/(?:div|span|section|body|html|p|a|ul|li|table|tr|td|form|button|script|style|h[1-6])>/i.test(s)) add('html', 7);
  if (/\b(?:class|href|src|aria-[a-z]+|data-[a-z-]+)="[^"]*"/.test(s)) add('html', 4);

  // SQL
  if (/\bSELECT\b[\s\S]{1,120}\bFROM\b/i.test(s)) add('sql', 10);
  if (/\b(?:CREATE\s+(?:VIRTUAL\s+)?TABLE|INSERT\s+INTO|UPDATE\s+\w+\s+SET|DELETE\s+FROM|ALTER\s+TABLE|DROP\s+TABLE|WITH\s+\w+\s+AS\s*\()/i.test(s)) add('sql', 10);
  if (/\b(?:WHERE|GROUP\s+BY|ORDER\s+BY|INNER\s+JOIN|LEFT\s+JOIN|HAVING|LIMIT\s+\d+|PRIMARY\s+KEY|NOT\s+NULL|VARCHAR)\b/i.test(s)) add('sql', 5);
  if (/\bINTEGER\b/.test(s) && /\b(?:TABLE|CREATE|PRIMARY|COLUMN|NULL)\b/i.test(s)) add('sql', 5);
  if (/^\s*--/m.test(s) && /\b(?:SELECT|FROM|TABLE|JOIN|WHERE)\b/i.test(s)) add('sql', 3);

  // Rust
  if (/\b(?:pub\s+)?(?:async\s+)?fn\s+[a-z_]\w*\s*(?:<[^>]+>)?\s*\(/.test(s)) add('rust', 9);
  if (/\blet\s+mut\b/.test(s)) add('rust', 8);
  if (/\b(?:impl|trait|mod|crate|pub\(crate\)|match\s+\S+\s*\{)\b/.test(s)) add('rust', 7);
  if (/\b(?:Vec|Option|Result|Box|Arc|Mutex)<|::\w+|#\[(?:derive|test|cfg|allow)|println!\(|format!\(|vec!\[/.test(s)) add('rust', 7);
  if (/\bHashMap</.test(s) && !/\bnew\s+HashMap\b/.test(s)) add('rust', 6);
  if (/->\s*(?:Result|Option|bool|usize|i32|i64|u32|u64|f64|String|Self|\(\))/.test(s)) add('rust', 6);
  if (/\buse\s+[a-z_]\w*::/.test(s)) add('rust', 7);

  // Go
  if (/^\s*package\s+[a-z_]\w*\s*$/m.test(s)) add('go', 11);
  if (/\bfunc\s+(?:\([^)]+\)\s*)?[A-Za-z_]\w*\s*\(/.test(s)) add('go', 9);
  if (/:=/.test(s) && !/==/.test(s.slice(0, 40))) add('go', 6);
  if (/\b(?:defer|go\s+func|chan\s+|select\s*\{|interface\{\}|fmt\.Print|errors\.New|context\.Context|if\s+err\s*!=\s*nil)\b/.test(s)) add('go', 8);
  if (/^\s*import\s+\(\s*$/m.test(s)) add('go', 6);
  if (/\btype\s+\w+\s+struct\s*\{/.test(s)) add('go', 8);

  // Java
  if (/\b(?:public|private|protected)\s+(?:static\s+)?(?:final\s+)?(?:class|interface|enum|record)\s+\w+/.test(s)) add('java', 11);
  if (/\b(?:System\.out\.print|@Override|@Test|public\s+static\s+void\s+main|implements\s+\w+|extends\s+\w+|throws\s+\w+|ArrayList<|Collections\.|Integer\.parseInt|IllegalStateException|NumberFormatException|NullPointerException|RuntimeException)\b/.test(s)) add('java', 9);
  if (/\bnew\s+(?:HashMap|ArrayList|LinkedList|HashSet|TreeMap|StringBuilder)\s*<|\b(?:Map|List|Set)<\s*(?:String|Integer|Long|Object)\b/.test(s)) add('java', 10);
  if (/\bcatch\s*\(\s*[A-Z]\w*Exception\s+\w+\s*\)|\bthrow\s+new\s+[A-Z]\w*Exception\b/.test(s)) add('java', 9);
  if (/^\s*package\s+[a-z_][\w.]*;\s*$/m.test(s)) add('java', 10);
  if (/^\s*import\s+java\./m.test(s)) add('java', 10);
  if (/\b(?:private|public|protected)\s+(?:static\s+)?(?:final\s+)?(?:void|int|long|boolean|String|List<|Map<)\s+\w+/.test(s)) add('java', 7);

  // C / C++
  if (/^\s*#\s*include\s*[<"]/m.test(s)) add('c', 12);
  if (/^\s*#\s*(?:define|ifdef|ifndef|endif|pragma)\b/m.test(s)) add('c', 7);
  if (/\b(?:typedef\s+struct|sizeof\s*\(|printf\s*\(|fprintf\s*\(|snprintf\s*\(|malloc\s*\(|calloc\s*\(|free\s*\(|pthread_|uint(?:8|16|32|64)_t|int(?:32|64)_t|size_t|NULL)\b/.test(s)) add('c', 8);
  if (/\b(?:static\s+)?(?:const\s+)?(?:int|char|void|double|float|unsigned|struct\s+\w+)\s+\*?\w+\s*\(/.test(s)) add('c', 7);
  if (/->\w+/.test(s) && /;\s*$/m.test(s)) add('c', 4);

  // Python
  if (/^\s*(?:async\s+)?def\s+[a-zA-Z_]\w*\s*\([^)]*\)\s*(?:->\s*[^:]+)?:\s*$/m.test(s)) add('py', 10);
  if (/^\s*class\s+\w+(?:\([^)]*\))?:\s*$/m.test(s)) add('py', 8);
  if (/^\s*from\s+[\w.]+\s+import\s+/m.test(s)) add('py', 9);
  if (/^\s*with\s+.+\s+as\s+\w+:\s*$/m.test(s)) add('py', 10);
  if (/^\s*try:\s*$/m.test(s) && /^\s*except\b/m.test(s)) add('py', 10);
  if (/\b(?:elif\s+|self\.|__init__|__name__|isinstance\(|None\b|True\b|False\b|lambda\s+\w+:|asyncio\.|pytest\.|print\s*\()/.test(s)) add('py', 7);
  if (/\bfor\s+\w+\s+in\s+\S+/.test(s) && !/[;{}]/.test(s)) add('py', 6);
  if (/^\s*import\s+(?:os|sys|re|json|math|time|pathlib|typing|subprocess|unittest|dataclasses)\b/m.test(s)) add('py', 8);
  if (/^\s*@\w+(?:\([^)]*\))?\s*$/m.test(s) && /\bdef\s+/.test(s)) add('py', 5);

  // Shell / Bash
  if (/^#!\/(?:usr\/bin\/env\s+)?(?:ba|z|da)?sh\b/.test(s)) add('sh', 12);
  if (/\b(?:set\s+-[euo]+|export\s+[A-Z_]\w*=|\becho\s+|\bfi\b|\besac\b|\bdone\b|\bthen\b)/.test(s)) add('sh', 7);
  if (/\$\([^)]+\)|\$\{[A-Za-z_]\w*[^}]*\}|\[\[\s+/.test(s)) add('sh', 6);
  if (/^\s*(?:\$\s+)?(?:git|curl|grep|awk|sed|chmod|chown|mkdir|rm\s+-rf|systemctl|journalctl|docker|kubectl|make|cargo|npm|pip|tar|rsync|scp|find|xargs|ln\s+-s)\s+/m.test(s)) add('sh', 8);
  if (/\|\s*(?:grep|awk|sed|head|tail|sort|uniq|wc|jq|xargs)\b/.test(s)) add('sh', 5);

  // JavaScript / TypeScript
  if (/\b(?:const|let|var)\s+[a-zA-Z_$]\w*\s*(?::\s*[^=]+)?=/.test(s) && !/\blet\s+mut\b/.test(s)) add('js', 7);
  if (/=>\s*(?:\{|[^\s;])/.test(s)) add('js', 7);
  if (/^\s*import\s+(?:\{[^}]+\}|\*\s+as\s+\w+|\w+)\s+from\s+['"][^'"]+['"]/m.test(s)) add('js', 10);
  if (/^\s*export\s+(?:default\s+)?(?:async\s+)?(?:function|const|class|interface|type)\b/m.test(s)) add('js', 9);
  if (/\b(?:console\.(?:log|error|warn)|document\.|window\.|Promise\.|async\s+function|function\s+\w+\s*\(|undefined\b|===|!==|module\.exports|require\(['"])/.test(s)) add('js', 7);
  if (/\b(?:interface|type)\s+\w+\s*(?:<[^>]+>)?\s*(?:=|\{)/.test(s) && !/\bstruct\s*\{/.test(s)) add('js', 5);

  // JSON fallback (unparsed or snippet)
  if (/^\s*"[^"]+"\s*:\s*(?:"|\d|true|false|null|\[|\{)/m.test(s)) add('json', 5);

  let best: AutoUiCodeLang = 'sh';
  let bestScore = -1;
  let secondScore = -1;
  for (const lang of Object.keys(scores) as AutoUiCodeLang[]) {
    const sc = scores[lang];
    if (sc > bestScore) {
      secondScore = bestScore;
      bestScore = sc;
      best = lang;
    } else if (sc > secondScore) {
      secondScore = sc;
    }
  }
  const marginRaw = bestScore > 0 ? (bestScore - Math.max(0, secondScore)) / bestScore : 0;
  const confidence = Math.round(Math.min(0.99, Math.max(0.5, 0.55 + 0.44 * marginRaw)) * 10000) / 10000;
  return {
    label: best,
    confidence,
    margin: Math.round(marginRaw * 10000) / 10000,
    reason: `code_score=${bestScore}_vs_${Math.max(0, secondScore)}`,
  };
}

/**
 * Pure-code execution progress stage policy. Uses the full tool detail
 * (`tool · args`) so `bash · rg ...` is research rather than generic shell.
 */
export function classifyProgressStageByCode(raw: string): CodePolicyPrediction<AutoUiProgressStage> {
  const s = String(raw || '').trim().toLowerCase();
  if (!s) return { label: 'other', confidence: 0.8, margin: 0.6, reason: 'empty' };
  const tool = s.split(' · ')[0];
  const modify = /(^|\b)(edit|write|patch|apply|multiedit)(\b|$)|sed\s+-i|cat\s*>|tee\s+|apply_patch/.test(s);
  if (modify) return { label: 'modify', confidence: 0.95, margin: 0.9, reason: 'edit_or_write' };
  const verify = /\b(?:cargo|ctest|pytest|unittest|go test|npm test|make (?:test|check|build)|clippy|benchmark|lint|verify|build|test)\b|--test\b|_test\b/.test(s);
  if (verify) return { label: 'verify', confidence: 0.94, margin: 0.88, reason: 'test_or_build' };
  if (/^(nmem|obelisk|read|grep|glob|search|fetch|web|ls)\b/.test(tool)
    || /\b(?:rg|grep|read|cat|head|tail|sed -n|find|ls|query|select)\b/.test(s)
    || /\b(nmem|obelisk)\b/.test(s)) {
    return { label: 'research', confidence: 0.93, margin: 0.86, reason: 'search_or_read' };
  }
  return { label: 'other', confidence: 0.85, margin: 0.7, reason: 'other_tool' };
}

/**
 * Pure-code Markdown table layout policy. Counts header cells and picks:
 *   2 cols -> kv_rows (key/value rows with the header row inside the table grid)
 *   3-4 cols -> native_table (Card 2.0 table with real column headers)
 *   >=5 cols -> row_cards (one labelled card per row, avoiding ambiguous wide columns)
 */
export function classifyTableLayoutByCode(raw: string): CodePolicyPrediction<AutoUiTableLayout> {
  const lines = String(raw || '').replace(/\r\n?/g, '\n').split('\n').map((l) => l.trim()).filter(Boolean);
  const header = lines.find((l) => l.startsWith('|') && l.endsWith('|'));
  if (!header) return { label: 'fallback_markdown', confidence: 0.9, margin: 0.8, reason: 'no_pipe_header' };
  const body = header.slice(1, -1);
  let cells = 0;
  let current = '';
  for (let i = 0; i < body.length; i++) {
    const ch = body[i];
    if (ch === '\\' && i + 1 < body.length) { current += ch + body[++i]; continue; }
    if (ch === '|') { cells += 1; current = ''; continue; }
    current += ch;
  }
  cells += 1;
  if (cells < 2) return { label: 'fallback_markdown', confidence: 0.9, margin: 0.8, reason: 'single_column' };
  if (cells === 2) return { label: 'kv_rows', confidence: 0.96, margin: 0.92, reason: `columns_${cells}` };
  if (cells <= 4) return { label: 'native_table', confidence: 0.95, margin: 0.9, reason: `columns_${cells}` };
  return { label: 'row_cards', confidence: 0.96, margin: 0.92, reason: `columns_${cells}` };
}


/**
 * Pure-code Markdown prose summary extractor. Skips headings, fenced code,
 * Markdown tables, bullets/ordered lists, blockquotes, standalone bold
 * section labels and bare link lines so a card summary is never a duplicated
 * table/list wall; falls back to `fallback` when no prose paragraph exists.
 */
export function summaryFromMarkdownByCode(raw: string, fallback = '', maxChars = 240): string {
  const normalized = String(raw || '').replace(/\r\n?/g, '\n');
  let fence: string | null = null;
  const parts: string[] = [];
  for (const line of normalized.split('\n')) {
    const trimmed = line.trim();
    if (trimmed.startsWith('```') || trimmed.startsWith('~~~')) {
      const marker = trimmed[0];
      if (fence === null) fence = marker;
      else if (fence === marker) fence = null;
      continue;
    }
    if (fence !== null || !trimmed) continue;
    if (/^#{1,6}\s/.test(trimmed)) continue;
    if (trimmed.startsWith('|') || trimmed.startsWith('>')) continue;
    if (/^(?:[-*+]\s+|\d+[.)]\s+)/.test(trimmed)) continue;
    if (/^\*\*[^*\n]+\*\*$/.test(trimmed) || /^__[^_\n]+__$/.test(trimmed)) continue;
    if (/^\[[^\]]+\]\([^)]+\)$/.test(trimmed) || /^https?:\/\/\S+$/.test(trimmed)) continue;
    parts.push(trimmed);
    if ([...parts.join(' ')].length >= maxChars) break;
  }
  const joined = parts.join(' ').replace(/\s+/g, ' ').trim();
  const source = joined || String(fallback || '').trim();
  const chars = [...source.replace(/\s+/g, ' ')];
  if (chars.length <= maxChars) return chars.join('');
  return chars.slice(0, maxChars).join('');
}


/**
 * Pure-code list layout policy. A section body with >=2 top-level bold bullet
 * groups and nested child bullets (for example `- **mirror 实测**：` followed by
 * indented evidence) is promoted to layered sections instead of one flat wall.
 */
export function classifyListLayoutByCode(raw: string): CodePolicyPrediction<AutoUiListLayout> {
  const lines = String(raw || '').replace(/\r\n?/g, '\n').split('\n').map((l) => l.trimEnd()).filter((l) => l.trim());
  let groups = 0;
  let nestedChildren = 0;
  let insideGroup = false;
  for (const line of lines) {
    const indent = line.length - line.trimStart().length;
    const t = line.trim();
    if (/^[-*+]\s+\*\*[^*]+\*\*/.test(t) && indent <= 1) {
      groups += 1;
      insideGroup = true;
    } else if (insideGroup && /^[-*+]\s+/.test(t) && indent >= 2) {
      nestedChildren += 1;
    } else if (indent <= 1 && !t.startsWith('- ')) {
      insideGroup = false;
    }
  }
  if (groups >= 2 && nestedChildren >= 2 && nestedChildren >= groups) {
    return { label: 'nested_sections', confidence: 0.96, margin: 0.9, reason: `nested_groups=${groups}_children=${nestedChildren}` };
  }
  return { label: 'flat_list', confidence: 0.94, margin: 0.84, reason: `groups=${groups}_children=${nestedChildren}` };
}


const PRESENTATION_CUES: Record<AutoUiPresentationLabel, string[]> = {
  risk: ['严重', '风险', '阻塞', '阻断', '停止服务', '立即回滚', '回滚失败', '告警', '事故', '故障', '紧急', '致命', '不可用', '需立即', 'critical', 'blocker', 'blocked', 'rollback failed', 'incident', 'outage', 'urgent', 'fatal', 'risk', 'warning'],
  action: ['下一步', '行动', '待办', '需要你', '请确认', '请 review', '请review', '待处理', '待补充', '待观测', '剩余', '后续', '跟进', 'todo', 'next step', 'action item', 'action', 'remaining', 'follow up', 'follow-up', 'please'],
  verification: ['验证', '校验', '测试', '回读', '验收', '回归', '单测', 'lint', 'ctest', 'pytest', 'cargo test', 'passed', '通过', 'verify', 'validation', 'readback', 'smoke', 'e2e'],
  benefit: ['收益', '提升', '降低', '下降', '优化', '更快', '节省', '减少', '改善', '优势', 'benefit', 'improved', 'faster', 'reduced', 'saved', 'gain', 'win'],
  metric: ['指标', '统计', '占比', '吞吐', '延迟', '内存', 'qps', 'p99', 'rows', 'ms', '%', 'metric', 'throughput', 'latency', 'count', 'table'],
  lead: ['结论', '摘要', '总结', '概述', '结果', '已完成', '完成', 'summary', 'conclusion', 'overview', 'result', 'completed', 'done'],
  detail: ['详情', '背景', '说明', '参考', '证据', '变更', '历史', '记录', '文档', '规范', '契约', 'detail', 'background', 'note', 'reference', 'changelog', 'history', 'evidence', 'docs', 'readme'],
};

const PRESENTATION_ORDER: AutoUiPresentationLabel[] = ['risk', 'action', 'verification', 'benefit', 'metric', 'lead', 'detail'];
const PRESENTATION_WEIGHTS: Record<AutoUiPresentationLabel, number> = {
  risk: 3, action: 2, verification: 2, benefit: 2, metric: 1, lead: 1, detail: 1,
};
const PRESENTATION_RISK_NEGATIONS = ['无风险', '无告警', '无异常', '无错误', '不会阻塞', '非阻塞', 'no risk', 'no warning', 'no error', 'no errors', 'not blocked'];

function countPresentationCues(text: string, cues: string[]): number {
  let hits = 0;
  for (const cue of cues) {
    if (text.includes(cue)) hits += 1;
  }
  return hits;
}

/**
 * Pure-code adaptive presentation policy. Maps a section (heading + body) to
 * one of seven presentation roles with cue-weighted scoring; renderers map
 * roles to hierarchy, semantic colors, collapsible detail and action affordances.
 */
export function classifyPresentationByCode(raw: string): CodePolicyPrediction<AutoUiPresentationLabel> {
  let text = String(raw ?? '').replace(/\r\n?/g, '\n').toLowerCase().trim();
  if (!text) return { label: 'detail', confidence: 0.8, margin: 0.5, reason: 'empty' };
  for (const negation of PRESENTATION_RISK_NEGATIONS) {
    text = text.split(negation).join(' ');
  }
  const lines = text.split('\n').map((line) => line.trim()).filter(Boolean);
  const heading = lines[0] || '';
  const body = lines.slice(1).join('\n');
  let best: AutoUiPresentationLabel = 'detail';
  let bestScore = 0;
  let secondScore = 0;
  for (const label of PRESENTATION_ORDER) {
    const cues = PRESENTATION_CUES[label];
    const score = (countPresentationCues(heading, cues) * 2 + countPresentationCues(body, cues)) * PRESENTATION_WEIGHTS[label];
    if (score > bestScore) {
      secondScore = bestScore;
      bestScore = score;
      best = label;
    } else if (score > secondScore) {
      secondScore = score;
    }
  }
  if (bestScore === 0) {
    return { label: 'detail', confidence: 0.88, margin: 0.7, reason: 'detail_default' };
  }
  const marginRaw = bestScore > 0 ? (bestScore - secondScore) / bestScore : 0;
  const confidence = Math.round(Math.min(0.99, 0.82 + 0.17 * marginRaw) * 10000) / 10000;
  return {
    label: best,
    confidence,
    margin: Math.round(marginRaw * 10000) / 10000,
    reason: `presentation_${best}_score=${bestScore}_runner=${secondScore}`,
  };
}
