//! Pure-code Heuristic-Learning policies for the Auto-UI block router and
//! code-language detector. Mirrors `auto-ui-policies.ts` rule for rule.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

pub struct PolicyPrediction {
    pub label: &'static str,
    pub confidence: f64,
    pub margin: f64,
    pub reason: String,
}

fn round4(value: f64) -> f64 {
    (value * 10000.0).round() / 10000.0
}

macro_rules! regex_static {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($pat).expect("auto-ui policy regex must compile"));
    };
}

regex_static!(JSON_KEY_LINE, r#"^"[^"]+"\s*:"#);
regex_static!(TABLE_SEP, r"^\|?\s*:?-{2,}:?\s*(?:\|\s*:?-{2,}:?\s*)+\|?$");
regex_static!(
    DIFF_HEADER,
    r"^(?:diff --git |\*\*\* Begin Patch|\*\*\* Update File:|---\s+(?:a/|/dev/null|\S+\.\w+)|\+\+\+\s+(?:b/|/dev/null|\S+\.\w+)|@@(?:\s+-\d+|\s*$))"
);
regex_static!(CONFLICT_START, r"^<{7}");
regex_static!(CONFLICT_END, r"^>{7}");
regex_static!(QUOTE_LINE, r"^>\s*");
regex_static!(
    CHECK_LINE,
    r"^(?:(?:[-*•]\s*)?\[[ xX✓✗]\]|[✓✔✗✘☑☐✅❌○●]\s+\S)"
);
regex_static!(
    SPINNER_LINE,
    r"(?:\[\d{2}:\d{2}:\d{2}\]\s*)?[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏◐◓◑◒]"
);
regex_static!(BOX_LINE, r"[┌┐└┘├┤┬┴┼─│═║╔╗╚╝]|(?:\+[-=]{2,}\+)");
regex_static!(ARROW_LINE, r"(?:-->|<--|==>|->|<-|──▶|◀──|▼|▲)");
regex_static!(BRACKET_OR_PIPE, r"\[[^\]]+\]|\|");
regex_static!(ELAPSED_LINE, r"^\+\d+(?:\.\d+)?s\s*\|");
regex_static!(
    PROGRESS_GLYPH_LINE,
    r"^(?:(?:\[\d{2}:\d{2}:\d{2}\]\s*)?[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏◐◓◑◒▶▷»•]|>>\s|!!\s|\[\d+%\]|\d+%\s*[|█▓░])"
);
regex_static!(
    HEARTBEAT_LINE,
    r"(?i)\b(?:heartbeat|keepalive|ping ok|polling|still waiting)\b"
);
regex_static!(
    CHART_HINT,
    r"(?im)^(?:chart|series|metric|plot|graph|bar|line|spark)\s*[:=]"
);
regex_static!(CSV_NUM_LINE, r"^[^,\t]+(?:[,\t]\s*-?\d+(?:\.\d+)?%?){1,}$");
regex_static!(
    KV_NUM_LINE,
    r"(?i)^[A-Za-z0-9_.\-\u{4e00}-\u{9fff} ]{1,32}\s*[:=]\s*-?\d+(?:\.\d+)?(?:\s*(?:%|ms|s|kb|mb|gb|gib|qps|rps))?$"
);
regex_static!(
    KV_STRUCT_KEY,
    r"(?i)^(?:status|owner|repo|branch|commit|env|mode)\s*[:=]"
);
regex_static!(
    TS_LINE,
    r"^(?:\[?\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}|\[\d{2}:\d{2}:\d{2}|\d{2}:\d{2}:\d{2}[.,]\d{3})"
);
regex_static!(
    SEV_LINE,
    r"(?i)\b(?:INFO|WARN(?:ING)?|ERROR|FATAL|DEBUG|TRACE|PANIC|FAIL(?:ED)?|PASS(?:ED)?|OK)\b|^(?:错误|警告|信息|失败|完成|通过|调试)[：:]|exit(?:ed with)? code \d+|test session starts"
);
regex_static!(
    STACK_LINE,
    r#"^\s*(?:at\s+\S+\s*\(|File "[^"]+", line \d+|Caused by:|Traceback\b|goroutine \d+)"#
);
regex_static!(ENV_LINE, r"^[A-Z_]{2,}=");
regex_static!(MD_LIST_LINE, r"^(?:[-*+]\s+|\d+[.)]\s+)");
regex_static!(MD_BOLD_BULLET_LINE, r"^\s?[-*+]\s+\*\*[^*]+\*\*");
regex_static!(MD_BULLET_LINE, r"^\s*[-*+]\s+");
regex_static!(INI_SECTION, r"^\[[A-Za-z0-9_.-]+\]$");
regex_static!(COMMENT_HASH, r"^#\s*");
regex_static!(
    KV_LINE,
    r"^(?:[-*•]\s+)?[A-Za-z0-9_.\-\u{4e00}-\u{9fff} ]{1,36}\s*(?:(?::|：)\s+\S|=\s*\S)"
);
regex_static!(URL_PREFIX, r"(?i)^(?:https?|ftp)://");
regex_static!(
    CODE_KW_RE,
    r"\b(?:function|const|let|var|return|import|export|class|struct|impl|fn|def|pub|async|await|typedef|package|SELECT|FROM|WHERE)\b"
);
regex_static!(CODE_PUNCT_END, r"[;{}]\s*$");
regex_static!(
    BRACE_SEMI_LINE,
    r"(?i)[{}();]$|^\s*(?:fn |pub |impl |struct |enum |def |class |function |const |let |var |import |from |#include|package |SELECT |CREATE |INSERT |export |return |if\s*\(|for\s*\(|while\s*\(|----\s*MODULE|</?[a-z]+[\s>])"
);
regex_static!(
    SHELL_LINE,
    r"^\s*(?:#!/|(?:\$\s+)?(?:git|npm|node|python3?|cargo|make|curl|ssh|cd|ls|grep|sed|awk|docker|kubectl|systemctl|echo|export|set -|for\s+\w+\s+in\b|done\b|fi\b))"
);

regex_static!(LANG_JSON_PREFIX, r#"(?m)^[\[{]\s*\n?\s*"[^"]+"\s*:"#);
regex_static!(LANG_JS_KW, r"\b(?:function|const|let|var|return)\b");
regex_static!(TLA_MODULE, r"----+\s*MODULE\s+\w+\s*----+");
regex_static!(TLA_BAR, r"====+");
regex_static!(
    TLA_WORDS,
    r"\b(?:EXTENDS|VARIABLES|CONSTANTS|ASSUME|THEOREM|UNCHANGED|SUBSET|DOMAIN|EXCEPT)\b"
);
regex_static!(
    TLA_OPS,
    r"/\\|\\/|\\in\b|\\subseteq\b|\[\][A-Za-z_]|<>|\\E\b|\\A\b|\|->"
);
regex_static!(TLA_DEF, r"(?m)^\s*[A-Za-z_]\w*\s*==\s*");
regex_static!(TLA_SPEC, r"\b(?:Init|Next|Spec|TypeOK)\s*==");
regex_static!(HTML_DOCTYPE, r"(?i)<!DOCTYPE\s+html>");
regex_static!(
    HTML_TAG,
    r"(?i)<(?:html|head|body|div|span|section|article|main|nav|header|footer|form|input|button|table|thead|tbody|tr|td|th|ul|ol|li|script|style|link|meta|h[1-6]|p|a)\b[^>]*>"
);
regex_static!(
    HTML_CLOSE,
    r"(?i)</(?:div|span|section|body|html|p|a|ul|li|table|tr|td|form|button|script|style|h[1-6])>"
);
regex_static!(
    HTML_ATTR,
    r#"\b(?:class|href|src|aria-[a-z]+|data-[a-z-]+)="[^"]*""#
);
regex_static!(SQL_SELECT, r"(?is)\bSELECT\b[\s\S]{1,120}\bFROM\b");
regex_static!(
    SQL_DDL,
    r"(?i)\b(?:CREATE\s+(?:VIRTUAL\s+)?TABLE|INSERT\s+INTO|UPDATE\s+\w+\s+SET|DELETE\s+FROM|ALTER\s+TABLE|DROP\s+TABLE|WITH\s+\w+\s+AS\s*\()"
);
regex_static!(
    SQL_CLAUSE,
    r"(?i)\b(?:WHERE|GROUP\s+BY|ORDER\s+BY|INNER\s+JOIN|LEFT\s+JOIN|HAVING|LIMIT\s+\d+|PRIMARY\s+KEY|NOT\s+NULL|VARCHAR)\b"
);
regex_static!(SQL_INTEGER, r"\bINTEGER\b");
regex_static!(SQL_CTX, r"(?i)\b(?:TABLE|CREATE|PRIMARY|COLUMN|NULL)\b");
regex_static!(SQL_COMMENT, r"(?m)^\s*--");
regex_static!(
    RUST_FN,
    r"\b(?:pub\s+)?(?:async\s+)?fn\s+[a-z_]\w*\s*(?:<[^>]+>)?\s*\("
);
regex_static!(RUST_LET_MUT, r"\blet\s+mut\b");
regex_static!(
    RUST_KEYWORDS,
    r"\b(?:impl|trait|mod|crate|pub\(crate\)|match\s+\S+\s*\{)\b"
);
regex_static!(
    RUST_SYMBOLS,
    r"\b(?:Vec|Option|Result|Box|Arc|Mutex)<|::\w+|#\[(?:derive|test|cfg|allow)|println!\(|format!\(|vec!\["
);
regex_static!(RUST_HASHMAP, r"\bHashMap<");
regex_static!(JAVA_NEW_HASHMAP, r"\bnew\s+HashMap\b");
regex_static!(
    RUST_RETURN,
    r"->\s*(?:Result|Option|bool|usize|i32|i64|u32|u64|f64|String|Self|\(\))"
);
regex_static!(RUST_USE, r"\buse\s+[a-z_]\w*::");
regex_static!(GO_PACKAGE, r"(?m)^\s*package\s+[a-z_]\w*\s*$");
regex_static!(GO_FUNC, r"\bfunc\s+(?:\([^)]+\)\s*)?[A-Za-z_]\w*\s*\(");
regex_static!(GO_DECL, r":=");
regex_static!(
    GO_WORDS,
    r"\b(?:defer|go\s+func|chan\s+|select\s*\{|interface\{\}|fmt\.Print|errors\.New|context\.Context|if\s+err\s*!=\s*nil)\b"
);
regex_static!(GO_IMPORT_BLOCK, r"(?m)^\s*import\s+\(\s*$");
regex_static!(GO_STRUCT, r"\btype\s+\w+\s+struct\s*\{");
regex_static!(
    JAVA_TYPE,
    r"\b(?:public|private|protected)\s+(?:static\s+)?(?:final\s+)?(?:class|interface|enum|record)\s+\w+"
);
regex_static!(
    JAVA_WORDS,
    r"\b(?:System\.out\.print|@Override|@Test|public\s+static\s+void\s+main|implements\s+\w+|extends\s+\w+|throws\s+\w+|ArrayList<|Collections\.|Integer\.parseInt|IllegalStateException|NumberFormatException|NullPointerException|RuntimeException)\b"
);
regex_static!(
    JAVA_GENERIC,
    r"\bnew\s+(?:HashMap|ArrayList|LinkedList|HashSet|TreeMap|StringBuilder)\s*<|\b(?:Map|List|Set)<\s*(?:String|Integer|Long|Object)\b"
);
regex_static!(
    JAVA_EXCEPTION,
    r"\bcatch\s*\(\s*[A-Z]\w*Exception\s+\w+\s*\)|\bthrow\s+new\s+[A-Z]\w*Exception\b"
);
regex_static!(JAVA_PACKAGE, r"(?m)^\s*package\s+[a-z_][\w.]*;\s*$");
regex_static!(JAVA_IMPORT, r"(?m)^\s*import\s+java\.");
regex_static!(
    JAVA_MEMBER,
    r"\b(?:private|public|protected)\s+(?:static\s+)?(?:final\s+)?(?:void|int|long|boolean|String|List<|Map<)\s+\w+"
);
regex_static!(C_INCLUDE, r#"(?m)^\s*#\s*include\s*[<"]"#);
regex_static!(
    C_DIRECTIVE,
    r"(?m)^\s*#\s*(?:define|ifdef|ifndef|endif|pragma)\b"
);
regex_static!(
    C_WORDS,
    r"\b(?:typedef\s+struct|sizeof\s*\(|printf\s*\(|fprintf\s*\(|snprintf\s*\(|malloc\s*\(|calloc\s*\(|free\s*\(|pthread_|uint(?:8|16|32|64)_t|int(?:32|64)_t|size_t|NULL)\b"
);
regex_static!(
    C_FUNC,
    r"\b(?:static\s+)?(?:const\s+)?(?:int|char|void|double|float|unsigned|struct\s+\w+)\s+\*?\w+\s*\("
);
regex_static!(C_ARROW, r"->\w+");
regex_static!(C_SEMI_END, r"(?m);\s*$");
regex_static!(
    PY_DEF,
    r"(?m)^\s*(?:async\s+)?def\s+[a-zA-Z_]\w*\s*\([^)]*\)\s*(?:->\s*[^:]+)?:\s*$"
);
regex_static!(PY_CLASS, r"(?m)^\s*class\s+\w+(?:\([^)]*\))?:\s*$");
regex_static!(PY_FROM_IMPORT, r"(?m)^\s*from\s+[\w.]+\s+import\s+");
regex_static!(PY_WITH, r"(?m)^\s*with\s+.+\s+as\s+\w+:\s*$");
regex_static!(PY_TRY, r"(?m)^\s*try:\s*$");
regex_static!(PY_EXCEPT, r"(?m)^\s*except\b");
regex_static!(
    PY_WORDS,
    r"\b(?:elif\s+|self\.|__init__|__name__|isinstance\(|None\b|True\b|False\b|lambda\s+\w+:|asyncio\.|pytest\.|print\s*\()"
);
regex_static!(PY_FOR, r"\bfor\s+\w+\s+in\s+\S+");
regex_static!(PY_SEMI_BRACE, r"[;{}]");
regex_static!(
    PY_IMPORT,
    r"(?m)^\s*import\s+(?:os|sys|re|json|math|time|pathlib|typing|subprocess|unittest|dataclasses)\b"
);
regex_static!(PY_DECORATOR, r"(?m)^\s*@\w+(?:\([^)]*\))?\s*$");
regex_static!(PY_DEF_WORD, r"\bdef\s+");
regex_static!(SH_SHEBANG, r"^#!/(?:usr/bin/env\s+)?(?:ba|z|da)?sh\b");
regex_static!(
    SH_WORDS,
    r"\b(?:set\s+-[euo]+|export\s+[A-Z_]\w*=|\becho\s+|\bfi\b|\besac\b|\bdone\b|\bthen\b)"
);
regex_static!(SH_EXPANSION, r"\$\([^)]+\)|\$\{[A-Za-z_]\w*[^}]*\}|\[\[\s+");
regex_static!(
    SH_CMD,
    r"(?m)^\s*(?:\$\s+)?(?:git|curl|grep|awk|sed|chmod|chown|mkdir|rm\s+-rf|systemctl|journalctl|docker|kubectl|make|cargo|npm|pip|tar|rsync|scp|find|xargs|ln\s+-s)\s+"
);
regex_static!(
    SH_PIPE,
    r"\|\s*(?:grep|awk|sed|head|tail|sort|uniq|wc|jq|xargs)\b"
);
regex_static!(
    JS_VAR,
    r"\b(?:const|let|var)\s+[a-zA-Z_$]\w*\s*(?::\s*[^=]+)?="
);
regex_static!(JS_ARROW, r"=>\s*(?:\{|[^\s;])");
regex_static!(
    JS_IMPORT,
    r#"(?m)^\s*import\s+(?:\{[^}]+\}|\*\s+as\s+\w+|\w+)\s+from\s+['"][^'"]+['"]"#
);
regex_static!(
    JS_EXPORT,
    r"(?m)^\s*export\s+(?:default\s+)?(?:async\s+)?(?:function|const|class|interface|type)\b"
);
regex_static!(
    JS_WORDS,
    r#"\b(?:console\.(?:log|error|warn)|document\.|window\.|Promise\.|async\s+function|function\s+\w+\s*\(|undefined\b|===|!==|module\.exports|require\(['"])"#
);
regex_static!(
    JS_INTERFACE,
    r"\b(?:interface|type)\s+\w+\s*(?:<[^>]+>)?\s*(?:=|\{)"
);
regex_static!(JS_STRUCT, r"\bstruct\s*\{");
regex_static!(
    JSON_FALLBACK,
    r#"(?m)^\s*"[^"]+"\s*:\s*(?:"|\d|true|false|null|\[|\{)"#
);

fn trimmed_lines(s: &str) -> Vec<String> {
    s.split('\n')
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect()
}

fn ratio(count: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        count as f64 / total as f64
    }
}

fn count_matches(lines: &[String], re: &Regex) -> usize {
    lines.iter().filter(|line| re.is_match(line)).count()
}

fn json_chart_spec(value: &Value) -> bool {
    let Value::Object(map) = value else {
        return false;
    };
    let truthy = |key: &str| {
        map.get(key)
            .is_some_and(|v| !matches!(v, Value::Null) && v != &Value::Bool(false))
    };
    truthy("chart")
        || truthy("series")
        || (map
            .get("type")
            .is_some_and(|v| !matches!(v, Value::Null) && v != &Value::Bool(false))
            && (truthy("data") || truthy("values")))
}

fn plus_minus_candidate(line: &str) -> bool {
    let Some(rest) = line.strip_prefix(['+', '-']) else {
        return false;
    };
    if rest.len() >= 3 {
        let trimmed = rest.trim_start();
        if trimmed.starts_with("[ ") || trimmed.starts_with("[x]") || trimmed.starts_with("[X]") {
            return false;
        }
    } else if rest.trim_start().starts_with("[ ")
        || rest.trim_start().starts_with("[x]")
        || rest.trim_start().starts_with("[X]")
    {
        return false;
    }
    if rest.len() >= 3 {
        let mut chars = rest.chars();
        let first = chars.next().unwrap_or_default();
        let second = chars.next().unwrap_or_default();
        let third = chars.next().unwrap_or_default();
        if matches!(first, '+' | '-') && matches!(second, '+' | '-') && third.is_whitespace() {
            return false;
        }
    }
    true
}

pub fn classify_block_by_code(raw: &str) -> PolicyPrediction {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let s = normalized.trim();
    if s.is_empty() {
        return PolicyPrediction {
            label: "prose",
            confidence: 0.9,
            margin: 0.8,
            reason: "empty".to_string(),
        };
    }
    let non_empty = trimmed_lines(s);
    let n = non_empty.len();

    if (s.starts_with('{') && s.ends_with('}')) || (s.starts_with('[') && s.ends_with(']')) {
        match serde_json::from_str::<Value>(s) {
            Ok(parsed) => {
                if json_chart_spec(&parsed) {
                    return PolicyPrediction {
                        label: "chart-data",
                        confidence: 0.97,
                        margin: 0.9,
                        reason: "json_chart_spec".to_string(),
                    };
                }
                return PolicyPrediction {
                    label: "json",
                    confidence: 0.99,
                    margin: 0.95,
                    reason: "valid_json".to_string(),
                };
            }
            Err(_) => {
                let json_key_lines = count_matches(&non_empty, &JSON_KEY_LINE);
                if json_key_lines >= 2 && ratio(json_key_lines, n) >= 0.4 {
                    return PolicyPrediction {
                        label: "json",
                        confidence: 0.92,
                        margin: 0.8,
                        reason: "truncated_json".to_string(),
                    };
                }
            }
        }
    }

    let has_table_sep = non_empty.iter().any(|line| TABLE_SEP.is_match(line));
    let pipe_rows = non_empty
        .iter()
        .filter(|line| line.matches('|').count() >= 2)
        .count();
    if has_table_sep || (n >= 3 && ratio(pipe_rows, n) >= 0.75) {
        return PolicyPrediction {
            label: "table",
            confidence: 0.98,
            margin: 0.92,
            reason: if has_table_sep {
                "md_table_sep"
            } else {
                "pipe_rows"
            }
            .to_string(),
        };
    }

    let diff_header = non_empty.iter().any(|line| DIFF_HEADER.is_match(line));
    let has_conflict_start = non_empty.iter().any(|line| CONFLICT_START.is_match(line));
    let has_conflict_end = non_empty.iter().any(|line| CONFLICT_END.is_match(line));
    let plus_minus_lines = non_empty
        .iter()
        .filter(|line| plus_minus_candidate(line))
        .count();
    if diff_header
        || (has_conflict_start && has_conflict_end)
        || (n >= 4
            && ratio(plus_minus_lines, n) >= 0.45
            && non_empty.iter().any(|line| line.starts_with('+'))
            && non_empty.iter().any(|line| line.starts_with('-')))
    {
        let reason = if diff_header {
            "diff_header"
        } else if has_conflict_start {
            "conflict_markers"
        } else {
            "plus_minus_hunk"
        };
        return PolicyPrediction {
            label: "diff",
            confidence: 0.98,
            margin: 0.92,
            reason: reason.to_string(),
        };
    }

    let quote_lines = count_matches(&non_empty, &QUOTE_LINE);
    if quote_lines >= 1 && ratio(quote_lines, n) >= 0.6 {
        return PolicyPrediction {
            label: "callout",
            confidence: 0.97,
            margin: 0.9,
            reason: "blockquote_ratio".to_string(),
        };
    }

    let check_lines = count_matches(&non_empty, &CHECK_LINE);
    let has_spinner_line = non_empty.iter().any(|line| SPINNER_LINE.is_match(line));
    if !has_spinner_line && check_lines >= 2 && ratio(check_lines, n) >= 0.5 {
        return PolicyPrediction {
            label: "checklist",
            confidence: 0.98,
            margin: 0.92,
            reason: "checklist_ratio".to_string(),
        };
    }

    let box_lines = count_matches(&non_empty, &BOX_LINE);
    let arrow_lines = count_matches(&non_empty, &ARROW_LINE);
    if box_lines >= 2
        || (box_lines >= 1 && arrow_lines >= 1)
        || (n >= 3
            && ratio(arrow_lines, n) >= 0.5
            && non_empty.iter().any(|line| BRACKET_OR_PIPE.is_match(line)))
    {
        return PolicyPrediction {
            label: "diagram",
            confidence: 0.96,
            margin: 0.88,
            reason: if box_lines >= 2 {
                "ascii_boxes"
            } else {
                "flow_arrows"
            }
            .to_string(),
        };
    }

    let elapsed_lines = count_matches(&non_empty, &ELAPSED_LINE);
    let progress_glyphs = count_matches(&non_empty, &PROGRESS_GLYPH_LINE);
    let heartbeat_lines = count_matches(&non_empty, &HEARTBEAT_LINE);
    if (elapsed_lines >= 2 && ratio(elapsed_lines, n) >= 0.45)
        || (progress_glyphs >= 2 && ratio(progress_glyphs, n) >= 0.5)
        || (heartbeat_lines >= 3 && ratio(heartbeat_lines, n) >= 0.6)
    {
        let reason = if elapsed_lines >= 2 {
            "elapsed_stream"
        } else if heartbeat_lines >= 3 {
            "heartbeat_stream"
        } else {
            "progress_glyphs"
        };
        return PolicyPrediction {
            label: "trace-noise",
            confidence: 0.97,
            margin: 0.9,
            reason: reason.to_string(),
        };
    }

    let has_chart_hint = CHART_HINT.is_match(s);
    let csv_num_lines = count_matches(&non_empty, &CSV_NUM_LINE);
    let kv_num_lines = count_matches(&non_empty, &KV_NUM_LINE);
    if has_chart_hint
        || (n >= 3 && ratio(csv_num_lines, n) >= 0.65)
        || (n >= 3
            && ratio(kv_num_lines, n) >= 0.8
            && !non_empty.iter().any(|line| KV_STRUCT_KEY.is_match(line)))
    {
        let reason = if has_chart_hint {
            "chart_hint"
        } else if csv_num_lines >= 3 {
            "csv_numeric"
        } else {
            "numeric_series"
        };
        return PolicyPrediction {
            label: "chart-data",
            confidence: 0.93,
            margin: 0.82,
            reason: reason.to_string(),
        };
    }

    let ts_lines = count_matches(&non_empty, &TS_LINE);
    let sev_lines = count_matches(&non_empty, &SEV_LINE);
    let stack_lines = count_matches(&non_empty, &STACK_LINE);
    // Markdown bullet lists are structured prose, not a log fence: keep
    // verification evidence as markdown/table rows instead of plain_text.
    let list_lines = count_matches(&non_empty, &MD_LIST_LINE);
    let structured_list = list_lines >= 2 && ratio(list_lines, n) >= 0.6;
    if (ts_lines >= 2 && ratio(ts_lines, n) >= 0.4)
        || stack_lines >= 2
        || (!structured_list
            && n >= 2
            && ratio(sev_lines, n) >= 0.5
            && non_empty.iter().all(|line| line.chars().count() < 220)
            && !non_empty.iter().any(|line| ENV_LINE.is_match(line)))
    {
        let reason = if ts_lines >= 2 {
            "timestamp_log"
        } else if stack_lines >= 2 {
            "stack_trace"
        } else {
            "severity_log"
        };
        return PolicyPrediction {
            label: "log",
            confidence: 0.95,
            margin: 0.85,
            reason: reason.to_string(),
        };
    }

    let kv_body_lines: Vec<&String> = non_empty
        .iter()
        .filter(|line| !INI_SECTION.is_match(line) && !COMMENT_HASH.is_match(line))
        .collect();
    let kv_lines = kv_body_lines
        .iter()
        .filter(|line| KV_LINE.is_match(line) && !URL_PREFIX.is_match(line))
        .count();
    let avg_len = non_empty
        .iter()
        .map(|line| line.chars().count())
        .sum::<usize>() as f64
        / n.max(1) as f64;
    let code_kw_hits = CODE_KW_RE.find_iter(s).count();
    if !kv_body_lines.is_empty()
        && (n >= 2 || kv_body_lines.len() >= 2)
        && ratio(kv_lines, kv_body_lines.len()) >= 0.7
        && avg_len < 110.0
        && code_kw_hits < 2
        && !CODE_PUNCT_END.is_match(s)
    {
        return PolicyPrediction {
            label: "kv",
            confidence: 0.94,
            margin: 0.84,
            reason: "kv_pairs".to_string(),
        };
    }

    let brace_semi_lines = count_matches(&non_empty, &BRACE_SEMI_LINE);
    let shell_lines = count_matches(&non_empty, &SHELL_LINE);
    if (n >= 2 && ratio(brace_semi_lines + shell_lines, n) >= 0.45)
        || code_kw_hits >= 3
        || (shell_lines >= 2 && ratio(shell_lines, n) >= 0.45)
    {
        return PolicyPrediction {
            label: "code",
            confidence: 0.94,
            margin: 0.82,
            reason: if shell_lines >= 2 {
                "shell_commands"
            } else {
                "code_syntax"
            }
            .to_string(),
        };
    }

    PolicyPrediction {
        label: "prose",
        confidence: 0.92,
        margin: 0.8,
        reason: "prose_default".to_string(),
    }
}

/// Pure-code Markdown prose summary extractor. Skips headings, fences,
/// Markdown tables, lists, blockquotes, standalone bold headings and pure
/// link lines so card summaries never become a duplicated table/list wall.
pub fn summary_from_markdown_by_code(raw: &str, fallback: &str, max_chars: usize) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut fence: Option<char> = None;
    let mut parts: Vec<String> = Vec::new();
    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let marker = trimmed.chars().next().unwrap_or('`');
            match fence {
                None => fence = Some(marker),
                Some(current) if current == marker => fence = None,
                Some(_) => {}
            }
            continue;
        }
        if fence.is_some() || trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#')
            || trimmed.starts_with('|')
            || trimmed.starts_with('>')
            || MD_LIST_LINE.is_match(trimmed)
        {
            continue;
        }
        let standalone_bold =
            (trimmed.starts_with("**") && trimmed.ends_with("**") && trimmed.chars().count() > 4)
                || (trimmed.starts_with("__")
                    && trimmed.ends_with("__")
                    && trimmed.chars().count() > 4);
        if standalone_bold {
            continue;
        }
        if (trimmed.starts_with('[') && trimmed.contains("](") && trimmed.ends_with(')'))
            || trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
        {
            continue;
        }
        parts.push(trimmed.to_string());
        let joined_len: usize = parts.iter().map(|part| part.chars().count()).sum::<usize>()
            + parts.len().saturating_sub(1);
        if joined_len >= max_chars {
            break;
        }
    }
    let joined = parts
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let source = if joined.is_empty() {
        fallback
            .trim()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        joined
    };
    let chars: Vec<char> = source.chars().collect();
    if chars.len() <= max_chars {
        source
    } else {
        chars.into_iter().take(max_chars).collect()
    }
}

const LINK_RESTRICTED_DOMAINS: &[&str] = &[
    "github.com",
    "gitlab.com",
    "bitbucket.org",
    "byted.org",
    "bytedance.net",
    "bytedance.com",
    "internal",
    "corp",
    "intranet",
    "lan",
    "local",
    "localhost",
    "home.arpa",
];

fn link_host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn link_is_private_host(host: &str) -> bool {
    if host.starts_with('[') && host.ends_with(']') {
        let ip = &host[1..host.len() - 1];
        return ip == "::1"
            || ip.starts_with("fe80:")
            || ip.starts_with("fc")
            || ip.starts_with("fd")
            || ip.starts_with("::ffff:");
    }
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        let octets: Vec<u16> = parts.iter().filter_map(|p| p.parse::<u16>().ok()).collect();
        if octets.len() == 4 && octets.iter().all(|v| *v <= 255) {
            let (a, b) = (octets[0], octets[1]);
            return a == 0
                || a == 10
                || a == 127
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && b == 168)
                || (a == 100 && (64..=127).contains(&b));
        }
    }
    false
}

regex_static!(LINK_MD_RE, r"\]\(\s*<?([^)\s>]+)>?\s*\)");
regex_static!(
    LINK_SCHEME_RE,
    r#"(?:^|[\s(<])([a-zA-Z][a-zA-Z0-9+.-]*://[^\s)>,"']+)"#
);
regex_static!(LINK_MAILTO_RE, r#"(?:^|[\s(<])(mailto:[^\s)>,"']+)"#);
regex_static!(LINK_URI_SCHEME_RE, r"^([a-zA-Z][a-zA-Z0-9+.-]*)://");

/// Pure-code two-class link permission policy: `public` vs `restricted`.
const GENERIC_TITLE_CLAUSES: &[&str] = &[
    "已完成",
    "已完成修正",
    "已修复",
    "修复完成",
    "完成",
    "结论",
    "总结",
    "摘要",
    "评估结论",
    "结果",
    "验证",
    "背景",
    "说明",
];

/// Pure-code concise header title: first informative clause, capped to
/// `max_chars` CJK chars or `max_chars * 2` ASCII chars.
pub fn concise_title_by_code(raw: &str, max_chars: usize) -> String {
    let Some(first_line) = raw
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
    else {
        return String::new();
    };
    let mut line = first_line
        .trim_start_matches(|ch: char| ch == '#')
        .trim()
        .to_string();
    if let Some(rest) = line.strip_prefix('>') {
        line = rest.trim().to_string();
    }
    if line.starts_with("**") {
        if let Some(end) = line[2..].find("**") {
            line = line[2..2 + end].trim().to_string();
        }
    }
    for prefix in ["标题:", "标题：", "title:", "title：", "Title:", "Title："] {
        if let Some(rest) = line.strip_prefix(prefix) {
            line = rest.trim().to_string();
            break;
        }
    }
    for prefix in [
        "评估结论:",
        "评估结论：",
        "结论:",
        "结论：",
        "summary:",
        "summary：",
    ] {
        if let Some(rest) = line.strip_prefix(prefix) {
            line = rest.trim().to_string();
            break;
        }
    }
    let clauses: Vec<&str> = line
        .split(['，', ',', '；', ';', '。', '！', '？', '!', '?'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let non_generic = |clause: &str| -> bool {
        let normalized: String = clause
            .chars()
            .filter(|ch| !ch.is_whitespace() && *ch != ':' && *ch != '：')
            .collect();
        normalized.chars().count() >= 4 && !GENERIC_TITLE_CLAUSES.contains(&normalized.as_str())
    };
    let mut pick = clauses
        .iter()
        .copied()
        .find(|clause| non_generic(clause))
        .or_else(|| clauses.first().copied())
        .unwrap_or(line.as_str())
        .trim_end_matches([':', '：'])
        .trim()
        .to_string();
    if pick.is_empty() {
        pick = line.trim().to_string();
    }
    // Width-aware cap: 24 CJK chars or 48 ASCII columns. Mixed CJK/ASCII
    // titles use the same display budget instead of cutting every 24
    // characters mid-word, and an ASCII word is never split in half.
    let char_width = |ch: char| -> usize {
        if ('\u{3040}'..='\u{30ff}').contains(&ch)
            || ('\u{3400}'..='\u{9fff}').contains(&ch)
            || ('\u{f900}'..='\u{faff}').contains(&ch)
        {
            2
        } else {
            1
        }
    };
    let max_width = max_chars * 2;
    let chars: Vec<char> = pick.chars().collect();
    let mut width = 0usize;
    let mut cut = 0usize;
    while cut < chars.len() {
        let w = char_width(chars[cut]);
        if width + w > max_width {
            break;
        }
        width += w;
        cut += 1;
    }
    if cut >= chars.len() {
        return pick;
    }
    let is_word = |ch: char| ch.is_ascii_alphanumeric() || ch == '_';
    if cut > 0 && is_word(chars[cut]) && is_word(chars[cut - 1]) {
        let mut back = cut - 1;
        while back > 0 && is_word(chars[back - 1]) {
            back -= 1;
        }
        if back > 0 {
            cut = back;
        }
    }
    let min_back = cut.saturating_sub(16).max(1);
    let mut separated = false;
    let mut back = cut.saturating_sub(1);
    loop {
        if matches!(chars[back], '、' | '，' | ',' | '；' | ';' | '：' | ':') {
            cut = back;
            separated = true;
            break;
        }
        if back <= min_back {
            break;
        }
        back -= 1;
    }
    if !separated {
        let mut back = cut.saturating_sub(1);
        loop {
            if chars[back].is_whitespace() {
                cut = back;
                break;
            }
            if back <= min_back {
                break;
            }
            back -= 1;
        }
    }
    chars
        .into_iter()
        .take(cut)
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn classify_link_by_code(raw: &str) -> PolicyPrediction {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return PolicyPrediction {
            label: "restricted",
            confidence: 0.7,
            margin: 0.4,
            reason: "empty_deny_default".to_string(),
        };
    }
    let mut url = String::new();
    if let Some(caps) = LINK_MD_RE.captures(trimmed) {
        url = caps
            .get(1)
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();
    } else {
        if let Some(caps) = LINK_SCHEME_RE.captures(trimmed) {
            url = caps
                .get(1)
                .map(|m| {
                    m.as_str()
                        .trim_end_matches(['.', ',', ';', ':', '!', '?'])
                        .to_string()
                })
                .unwrap_or_default();
        }
        if url.is_empty() {
            if let Some(caps) = LINK_MAILTO_RE.captures(trimmed) {
                url = caps
                    .get(1)
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_default();
            }
        }
    }
    if url.is_empty() {
        return PolicyPrediction {
            label: "restricted",
            confidence: 0.72,
            margin: 0.44,
            reason: "no_url_deny_default".to_string(),
        };
    }
    let Some(scheme_caps) = LINK_URI_SCHEME_RE.captures(&url) else {
        if url.to_ascii_lowercase().starts_with("mailto:") {
            return PolicyPrediction {
                label: "public",
                confidence: 0.9,
                margin: 0.8,
                reason: "mailto_public".to_string(),
            };
        }
        return PolicyPrediction {
            label: "restricted",
            confidence: 0.9,
            margin: 0.8,
            reason: "non_web_scheme".to_string(),
        };
    };
    let scheme = scheme_caps
        .get(1)
        .map(|m| m.as_str().to_ascii_lowercase())
        .unwrap_or_default();
    if scheme != "http" && scheme != "https" {
        return PolicyPrediction {
            label: "restricted",
            confidence: 0.92,
            margin: 0.84,
            reason: "non_http_scheme".to_string(),
        };
    }
    let after_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or("");
    let mut authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_string();
    if let Some(at) = authority.rfind('@') {
        authority = authority[at + 1..].to_string();
    }
    let host = if authority.starts_with('[') {
        match authority.find(']') {
            Some(end) => authority[..=end].to_ascii_lowercase(),
            None => authority.to_ascii_lowercase(),
        }
    } else {
        authority
            .split(':')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    };
    let host = host.trim_end_matches('.');
    if host.is_empty() {
        return PolicyPrediction {
            label: "restricted",
            confidence: 0.85,
            margin: 0.7,
            reason: "empty_host".to_string(),
        };
    }
    if link_is_private_host(host) {
        return PolicyPrediction {
            label: "restricted",
            confidence: 0.97,
            margin: 0.94,
            reason: "private_host".to_string(),
        };
    }
    if LINK_RESTRICTED_DOMAINS
        .iter()
        .any(|domain| link_host_matches(host, domain))
    {
        return PolicyPrediction {
            label: "restricted",
            confidence: 0.97,
            margin: 0.94,
            reason: "code_or_internal_host".to_string(),
        };
    }
    PolicyPrediction {
        label: "public",
        confidence: 0.96,
        margin: 0.92,
        reason: "public_host".to_string(),
    }
}

regex_static!(LAYOUT_MD_LINK_RE, r"\[[^\]]*\]\(\s*<?[^)]+>?\s*\)");
regex_static!(LAYOUT_AUTO_LINK_RE, r"<[a-zA-Z][a-zA-Z0-9+.-]*:[^>\s]+>");
regex_static!(
    LAYOUT_URL_RE,
    r#"(?:^|[\s(<])(?:[a-zA-Z][a-zA-Z0-9+.-]*://|mailto:)[^\s)>,"']+"#
);
regex_static!(LAYOUT_BULLET_RE, r"^\s*(?:[-*+]|\d+[.)])\s+");

/// Pure-code two-class link layout policy: `inline_compact` (text + button
/// adjacent on the same row) vs `standalone` (link-only line).
/// Pure-code execution progress stage: research, modify, verify or other.
/// Pure-code Markdown table layout policy: 2 cols -> kv_rows, 3-4 ->
/// native_table, 5+ -> row_cards, no pipe header -> fallback_markdown.
pub fn classify_table_layout_by_code(raw: &str) -> PolicyPrediction {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let header = normalized
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with('|') && line.ends_with('|'));
    let Some(header) = header else {
        return PolicyPrediction {
            label: "fallback_markdown",
            confidence: 0.9,
            margin: 0.8,
            reason: "no_pipe_header".to_string(),
        };
    };
    let body = &header[1..header.len() - 1];
    let mut cells = 0usize;
    let mut chars = body.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let _ = chars.next();
            continue;
        }
        if ch == '|' {
            cells += 1;
        }
    }
    cells += 1;
    if cells < 2 {
        return PolicyPrediction {
            label: "fallback_markdown",
            confidence: 0.9,
            margin: 0.8,
            reason: "single_column".to_string(),
        };
    }
    if cells == 2 {
        return PolicyPrediction {
            label: "kv_rows",
            confidence: 0.96,
            margin: 0.92,
            reason: format!("columns_{cells}"),
        };
    }
    if cells <= 4 {
        return PolicyPrediction {
            label: "native_table",
            confidence: 0.95,
            margin: 0.9,
            reason: format!("columns_{cells}"),
        };
    }
    PolicyPrediction {
        label: "row_cards",
        confidence: 0.96,
        margin: 0.92,
        reason: format!("columns_{cells}"),
    }
}

pub fn classify_progress_stage_by_code(raw: &str) -> PolicyPrediction {
    let lower = raw.trim().to_lowercase();
    if lower.is_empty() {
        return PolicyPrediction {
            label: "other",
            confidence: 0.8,
            margin: 0.6,
            reason: "empty".to_string(),
        };
    }
    let tool = lower.split(" · ").next().unwrap_or("");
    let has_word = |word: &str| {
        lower
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'))
            .any(|token| token == word)
    };
    let modify = matches!(tool, "edit" | "write" | "patch" | "apply" | "multiedit")
        || lower.contains("sed -i")
        || lower.contains("cat >")
        || lower.contains("tee ")
        || lower.contains("apply_patch");
    if modify {
        return PolicyPrediction {
            label: "modify",
            confidence: 0.95,
            margin: 0.9,
            reason: "edit_or_write".to_string(),
        };
    }
    let verify = [
        "cargo",
        "ctest",
        "pytest",
        "unittest",
        "clippy",
        "benchmark",
        "lint",
        "verify",
        "build",
        "test",
    ]
    .iter()
    .any(|word| has_word(word))
        || lower.contains("go test")
        || lower.contains("npm test")
        || lower.contains("make test")
        || lower.contains("make check")
        || lower.contains("--test");
    if verify {
        return PolicyPrediction {
            label: "verify",
            confidence: 0.94,
            margin: 0.88,
            reason: "test_or_build".to_string(),
        };
    }
    let research_tool = [
        "nmem", "obelisk", "read", "grep", "glob", "search", "fetch", "web", "ls",
    ]
    .iter()
    .any(|name| tool.starts_with(name));
    let research_word = [
        "rg", "grep", "read", "cat", "head", "tail", "find", "ls", "query", "select", "nmem",
        "obelisk",
    ]
    .iter()
    .any(|word| has_word(word))
        || lower.contains("sed -n");
    if research_tool || research_word {
        return PolicyPrediction {
            label: "research",
            confidence: 0.93,
            margin: 0.86,
            reason: "search_or_read".to_string(),
        };
    }
    PolicyPrediction {
        label: "other",
        confidence: 0.85,
        margin: 0.7,
        reason: "other_tool".to_string(),
    }
}

pub fn classify_link_layout_by_code(raw: &str) -> PolicyPrediction {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return PolicyPrediction {
            label: "standalone",
            confidence: 0.9,
            margin: 0.8,
            reason: "empty_standalone".to_string(),
        };
    }
    let mut rest = LAYOUT_MD_LINK_RE.replace_all(trimmed, " ").into_owned();
    rest = LAYOUT_AUTO_LINK_RE.replace_all(&rest, " ").into_owned();
    rest = LAYOUT_URL_RE.replace_all(&rest, " ").into_owned();
    rest = LAYOUT_BULLET_RE.replace(&rest, " ").into_owned();
    let has_text = rest
        .chars()
        .any(|ch| ch.is_ascii_alphanumeric() || ('\u{3400}'..='\u{9fff}').contains(&ch));
    if has_text {
        PolicyPrediction {
            label: "inline_compact",
            confidence: 0.96,
            margin: 0.92,
            reason: "text_with_link_compact".to_string(),
        }
    } else {
        PolicyPrediction {
            label: "standalone",
            confidence: 0.96,
            margin: 0.92,
            reason: "link_only".to_string(),
        }
    }
}

pub fn classify_lang_by_code(raw: &str) -> PolicyPrediction {
    let s = raw.trim();
    if s.is_empty() {
        return PolicyPrediction {
            label: "sh",
            confidence: 0.5,
            margin: 0.0,
            reason: "empty".to_string(),
        };
    }
    if (s.starts_with('{') && s.ends_with('}')) || (s.starts_with('[') && s.ends_with(']')) {
        match serde_json::from_str::<Value>(s) {
            Ok(Value::Object(_)) | Ok(Value::Array(_)) => {
                return PolicyPrediction {
                    label: "json",
                    confidence: 0.99,
                    margin: 0.95,
                    reason: "valid_json".to_string(),
                };
            }
            _ => {
                if LANG_JSON_PREFIX.is_match(s) && !LANG_JS_KW.is_match(s) {
                    return PolicyPrediction {
                        label: "json",
                        confidence: 0.93,
                        margin: 0.82,
                        reason: "json_prefix".to_string(),
                    };
                }
            }
        }
    }
    let mut scores = [0i32; 11];
    // order: rust, js, py, c, go, sh, sql, tla, json, html, java
    let mut add = |idx: usize, pts: i32| scores[idx] += pts;

    if TLA_MODULE.is_match(s) {
        add(7, 12);
    }
    if TLA_BAR.is_match(s) {
        add(7, 5);
    }
    if TLA_WORDS.is_match(s) {
        add(7, 7);
    }
    if TLA_OPS.is_match(s) {
        add(7, 6);
    }
    if TLA_DEF.is_match(s) {
        add(7, 5);
    }
    if TLA_SPEC.is_match(s) {
        add(7, 6);
    }

    if HTML_DOCTYPE.is_match(s) {
        add(9, 12);
    }
    if HTML_TAG.is_match(s) {
        add(9, 8);
    }
    if HTML_CLOSE.is_match(s) {
        add(9, 7);
    }
    if HTML_ATTR.is_match(s) {
        add(9, 4);
    }

    if SQL_SELECT.is_match(s) {
        add(6, 10);
    }
    if SQL_DDL.is_match(s) {
        add(6, 10);
    }
    if SQL_CLAUSE.is_match(s) {
        add(6, 5);
    }
    if SQL_INTEGER.is_match(s) && SQL_CTX.is_match(s) {
        add(6, 5);
    }
    if SQL_COMMENT.is_match(s) && SQL_CTX.is_match(s) {
        add(6, 3);
    }

    if RUST_FN.is_match(s) {
        add(0, 9);
    }
    if RUST_LET_MUT.is_match(s) {
        add(0, 8);
    }
    if RUST_KEYWORDS.is_match(s) {
        add(0, 7);
    }
    if RUST_SYMBOLS.is_match(s) {
        add(0, 7);
    }
    if RUST_HASHMAP.is_match(s) && !JAVA_NEW_HASHMAP.is_match(s) {
        add(0, 6);
    }
    if RUST_RETURN.is_match(s) {
        add(0, 6);
    }
    if RUST_USE.is_match(s) {
        add(0, 7);
    }

    if GO_PACKAGE.is_match(s) {
        add(4, 11);
    }
    if GO_FUNC.is_match(s) {
        add(4, 9);
    }
    if GO_DECL.is_match(s) && !s.chars().take(40).collect::<String>().contains("==") {
        add(4, 6);
    }
    if GO_WORDS.is_match(s) {
        add(4, 8);
    }
    if GO_IMPORT_BLOCK.is_match(s) {
        add(4, 6);
    }
    if GO_STRUCT.is_match(s) {
        add(4, 8);
    }

    if JAVA_TYPE.is_match(s) {
        add(10, 11);
    }
    if JAVA_WORDS.is_match(s) {
        add(10, 9);
    }
    if JAVA_GENERIC.is_match(s) {
        add(10, 10);
    }
    if JAVA_EXCEPTION.is_match(s) {
        add(10, 9);
    }
    if JAVA_PACKAGE.is_match(s) {
        add(10, 10);
    }
    if JAVA_IMPORT.is_match(s) {
        add(10, 10);
    }
    if JAVA_MEMBER.is_match(s) {
        add(10, 7);
    }

    if C_INCLUDE.is_match(s) {
        add(3, 12);
    }
    if C_DIRECTIVE.is_match(s) {
        add(3, 7);
    }
    if C_WORDS.is_match(s) {
        add(3, 8);
    }
    if C_FUNC.is_match(s) {
        add(3, 7);
    }
    if C_ARROW.is_match(s) && C_SEMI_END.is_match(s) {
        add(3, 4);
    }

    if PY_DEF.is_match(s) {
        add(2, 10);
    }
    if PY_CLASS.is_match(s) {
        add(2, 8);
    }
    if PY_FROM_IMPORT.is_match(s) {
        add(2, 9);
    }
    if PY_WITH.is_match(s) {
        add(2, 10);
    }
    if PY_TRY.is_match(s) && PY_EXCEPT.is_match(s) {
        add(2, 10);
    }
    if PY_WORDS.is_match(s) {
        add(2, 7);
    }
    if PY_FOR.is_match(s) && !PY_SEMI_BRACE.is_match(s) {
        add(2, 6);
    }
    if PY_IMPORT.is_match(s) {
        add(2, 8);
    }
    if PY_DECORATOR.is_match(s) && PY_DEF_WORD.is_match(s) {
        add(2, 5);
    }

    if SH_SHEBANG.is_match(s) {
        add(5, 12);
    }
    if SH_WORDS.is_match(s) {
        add(5, 7);
    }
    if SH_EXPANSION.is_match(s) {
        add(5, 6);
    }
    if SH_CMD.is_match(s) {
        add(5, 8);
    }
    if SH_PIPE.is_match(s) {
        add(5, 5);
    }

    if JS_VAR.is_match(s) && !RUST_LET_MUT.is_match(s) {
        add(1, 7);
    }
    if JS_ARROW.is_match(s) {
        add(1, 7);
    }
    if JS_IMPORT.is_match(s) {
        add(1, 10);
    }
    if JS_EXPORT.is_match(s) {
        add(1, 9);
    }
    if JS_WORDS.is_match(s) {
        add(1, 7);
    }
    if JS_INTERFACE.is_match(s) && !JS_STRUCT.is_match(s) {
        add(1, 5);
    }

    if JSON_FALLBACK.is_match(s) {
        add(8, 5);
    }

    let labels = [
        "rust", "js", "py", "c", "go", "sh", "sql", "tla", "json", "html", "java",
    ];
    let mut best = 5usize;
    let mut best_score = -1i32;
    let mut second_score = -1i32;
    for (idx, score) in scores.iter().enumerate() {
        if *score > best_score {
            second_score = best_score;
            best_score = *score;
            best = idx;
        } else if *score > second_score {
            second_score = *score;
        }
    }
    let margin_raw = if best_score > 0 {
        (best_score - second_score.max(0)) as f64 / best_score as f64
    } else {
        0.0
    };
    let confidence = round4((0.55 + 0.44 * margin_raw).clamp(0.5, 0.99));
    PolicyPrediction {
        label: labels[best],
        confidence,
        margin: round4(margin_raw),
        reason: format!("code_score={best_score}_vs_{}", second_score.max(0)),
    }
}

/// Pure-code list layout policy. A section body with >=2 top-level bold bullet
/// groups and nested child bullets is promoted to layered sections instead of
/// one flat evidence wall.
pub fn classify_list_layout_by_code(raw: &str) -> PolicyPrediction {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let mut groups = 0usize;
    let mut nested_children = 0usize;
    let mut inside_group = false;
    for line in lines {
        let indent = line
            .chars()
            .take_while(|ch| *ch == ' ' || *ch == '\t')
            .count();
        let trimmed = line.trim();
        if indent <= 1 && MD_BOLD_BULLET_LINE.is_match(trimmed) {
            groups += 1;
            inside_group = true;
        } else if inside_group && indent >= 2 && MD_BULLET_LINE.is_match(trimmed) {
            nested_children += 1;
        } else if indent <= 1 && !trimmed.starts_with("- ") && !trimmed.starts_with("* ") {
            inside_group = false;
        }
    }
    if groups >= 2 && nested_children >= 2 && nested_children >= groups {
        PolicyPrediction {
            label: "nested_sections",
            confidence: 0.96,
            margin: 0.9,
            reason: format!("nested_groups={groups}_children={nested_children}"),
        }
    } else {
        PolicyPrediction {
            label: "flat_list",
            confidence: 0.94,
            margin: 0.84,
            reason: format!("groups={groups}_children={nested_children}"),
        }
    }
}

const PRESENTATION_RISK_CUES: &[&str] = &[
    "严重",
    "风险",
    "阻塞",
    "阻断",
    "停止服务",
    "立即回滚",
    "回滚失败",
    "告警",
    "事故",
    "故障",
    "紧急",
    "致命",
    "不可用",
    "需立即",
    "critical",
    "blocker",
    "blocked",
    "rollback failed",
    "incident",
    "outage",
    "urgent",
    "fatal",
    "risk",
    "warning",
];
const PRESENTATION_ACTION_CUES: &[&str] = &[
    "下一步",
    "行动",
    "待办",
    "需要你",
    "请确认",
    "请 review",
    "请review",
    "待处理",
    "待补充",
    "待观测",
    "剩余",
    "后续",
    "跟进",
    "todo",
    "next step",
    "action item",
    "action",
    "remaining",
    "follow up",
    "follow-up",
    "please",
];
const PRESENTATION_VERIFICATION_CUES: &[&str] = &[
    "验证",
    "校验",
    "测试",
    "回读",
    "验收",
    "回归",
    "单测",
    "lint",
    "ctest",
    "pytest",
    "cargo test",
    "passed",
    "通过",
    "verify",
    "validation",
    "readback",
    "smoke",
    "e2e",
];
const PRESENTATION_BENEFIT_CUES: &[&str] = &[
    "收益", "提升", "降低", "下降", "优化", "更快", "节省", "减少", "改善", "优势", "benefit",
    "improved", "faster", "reduced", "saved", "gain", "win",
];
const PRESENTATION_METRIC_CUES: &[&str] = &[
    "指标",
    "统计",
    "占比",
    "吞吐",
    "延迟",
    "内存",
    "qps",
    "p99",
    "rows",
    "ms",
    "%",
    "metric",
    "throughput",
    "latency",
    "count",
    "table",
];
const PRESENTATION_LEAD_CUES: &[&str] = &[
    "结论",
    "摘要",
    "总结",
    "概述",
    "结果",
    "已完成",
    "完成",
    "summary",
    "conclusion",
    "overview",
    "result",
    "completed",
    "done",
];
const PRESENTATION_DETAIL_CUES: &[&str] = &[
    "详情",
    "背景",
    "说明",
    "参考",
    "证据",
    "变更",
    "历史",
    "记录",
    "文档",
    "规范",
    "契约",
    "detail",
    "background",
    "note",
    "reference",
    "changelog",
    "history",
    "evidence",
    "docs",
    "readme",
];
const PRESENTATION_RISK_NEGATIONS: &[&str] = &[
    "无风险",
    "无告警",
    "无异常",
    "无错误",
    "不会阻塞",
    "非阻塞",
    "no risk",
    "no warning",
    "no error",
    "no errors",
    "not blocked",
];
const PRESENTATION_ORDER: &[&str] = &[
    "risk",
    "action",
    "verification",
    "benefit",
    "metric",
    "lead",
    "detail",
];

fn presentation_cues(label: &str) -> &'static [&'static str] {
    match label {
        "risk" => PRESENTATION_RISK_CUES,
        "action" => PRESENTATION_ACTION_CUES,
        "verification" => PRESENTATION_VERIFICATION_CUES,
        "benefit" => PRESENTATION_BENEFIT_CUES,
        "metric" => PRESENTATION_METRIC_CUES,
        "lead" => PRESENTATION_LEAD_CUES,
        _ => PRESENTATION_DETAIL_CUES,
    }
}

fn presentation_weight(label: &str) -> usize {
    match label {
        "risk" => 3,
        "action" | "verification" | "benefit" => 2,
        _ => 1,
    }
}

fn count_presentation_cues(text: &str, cues: &[&str]) -> usize {
    cues.iter().filter(|cue| text.contains(**cue)).count()
}

/// Pure-code adaptive presentation policy: maps a section (heading + body) to
/// one of seven presentation roles using cue-weighted scoring. Renderers map
/// roles to hierarchy, semantic colors, collapsible detail and action affordances.
pub fn classify_presentation_by_code(raw: &str) -> PolicyPrediction {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n").to_lowercase();
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return PolicyPrediction {
            label: "detail",
            confidence: 0.8,
            margin: 0.5,
            reason: "empty".to_string(),
        };
    }
    let mut text = trimmed.to_string();
    for negation in PRESENTATION_RISK_NEGATIONS {
        text = text.replace(negation, " ");
    }
    let lines: Vec<&str> = text
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let heading = lines.first().copied().unwrap_or("");
    let body = lines.iter().skip(1).copied().collect::<Vec<_>>().join("\n");
    let mut best = "detail";
    let mut best_score = 0usize;
    let mut second_score = 0usize;
    for label in PRESENTATION_ORDER {
        let cues = presentation_cues(label);
        let score = (count_presentation_cues(heading, cues) * 2
            + count_presentation_cues(&body, cues))
            * presentation_weight(label);
        if score > best_score {
            second_score = best_score;
            best_score = score;
            best = label;
        } else if score > second_score {
            second_score = score;
        }
    }
    if best_score == 0 {
        return PolicyPrediction {
            label: "detail",
            confidence: 0.88,
            margin: 0.7,
            reason: "detail_default".to_string(),
        };
    }
    let margin_raw = (best_score - second_score) as f64 / best_score as f64;
    let confidence = round4((0.82 + 0.17 * margin_raw).min(0.99));
    let margin = round4(margin_raw);
    PolicyPrediction {
        label: best,
        confidence,
        margin,
        reason: format!("presentation_{best}_score={best_score}_runner={second_score}"),
    }
}
