//! Shared Auto-UI block router: 12-class pure-code block policy, 11-class
//! pure-code code-language detector, sanitizer and structural validators.
//!
//! Mirrors the TypeScript runtime (`auto-ui-features.ts` + `auto-ui-core.ts`)
//! field for field. Renderers remain product-owned: they map labels to native
//! primitives and fall back losslessly when confidence or validation fails.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::{json, Value};

pub mod model;
pub mod policies;
pub mod visual;

pub const FEATURE_COUNT: usize = 113;
pub const WORD_HASH_START: usize = 81;
const WORD_BUCKETS: usize = 32;

macro_rules! regex_static {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($pat).expect("relay auto-ui regex must compile"));
    };
}

regex_static!(ANSI_OSC, r"\x1b\][^\x07\x1b]{0,2048}(?:\x07|\x1b\\)");
regex_static!(ANSI_CSI, r"\x1b\[[0-9;?]*[ -/]*[@-~]");
regex_static!(ANSI_ESC, r"\x1b[@-_]");

regex_static!(
    SEP_RE,
    r"^\s*\|?\s*:?-{2,}:?\s*(?:\|\s*:?-{2,}:?\s*)*\|?\s*$"
);
regex_static!(TASK_RE, r"^\s*(?:[-*+]\s+)?\[[ xX]\]\s+\S");
regex_static!(BULLET_RE, r"^\s*[-*+]\s+");
regex_static!(ORDERED_RE, r"^\s*\d+[.)]\s+");
regex_static!(
    KV_COLON_RE,
    r"^\s*(?:[-*]\s+)?[A-Za-z_][A-Za-z0-9_.-]{0,40}\s*:\s+\S"
);
regex_static!(KV_EQ_RE, r"^\s*[A-Za-z_][A-Za-z0-9_.-]{0,40}\s*=\s*\S");
regex_static!(
    DIFF_HEAD_RE,
    r"^(?:diff --git |index [0-9a-f]{4,}\.\.|new file mode |deleted file mode |similarity index |rename (?:from|to) |--- (?:/dev/null|[ab]/)|(?:\+\+\+) (?:/dev/null|[ab]/)|\*\*\* (?:Update|Add|Delete) File:)"
);
regex_static!(HUNK_RE, r"^@@ -\d+(?:,\d+)? \+\d+(?:,\d+)? @@");
regex_static!(JSON_KEY_RE, r#"^\s*"[^"\n]{1,80}"\s*:"#);
regex_static!(
    TIMESTAMP_RE,
    r"^(?:\+\d+(?:\.\d+)?s\b|\[\d{1,2}:\d{2}(?::\d{2})?(?:\.\d+)?\]|\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}|\d{2}:\d{2}:\d{2}\b)"
);
regex_static!(
    ELAPSED_RE,
    r"(?i)\b\d+(?:\.\d+)?(?:s|ms|µs|us)\b|\b\d+%|=\d+\b|\belapsed\b|\bstep \d+/\d+"
);
regex_static!(
    SEV_ERR_RE,
    r"\b(?:ERROR|FATAL|PANIC|FAIL(?:ED|URE)?|BLOCKED|CRITICAL|Traceback)\b|error(?:\[[A-Z0-9]+\])?:|^\s*[✗✘✖]\s|错误|失败|异常|阻断|致命"
);
regex_static!(
    SEV_WARN_RE,
    r"\b(?:WARN|WARNING|SKIP(?:PED)?|FLAKY|DEPRECATED|TODO|FIXME)\b|warning(?:\[[^\]]+\])?:|警告|跳过|待办"
);
regex_static!(
    SEV_OK_RE,
    r"\b(?:PASS(?:ED)?|OK|SUCCESS|DONE)\b|^\s*[✓✔]\s|test result: ok|0 errors?\b|通过|成功|完成|正常"
);
regex_static!(
    LOG_LEVEL_RE,
    r"(?:^|\s)\[?(?:INFO|DEBUG|TRACE|NOTICE|WARN(?:ING)?|ERROR|FATAL)\]?[:\]\s]|^\s*(?:error|warning)\[|\b[\w./-]+\.(?:rs|ts|tsx|js|mjs|py|c|cc|cpp|h|hpp|go|sql|tla|md|json|toml|ya?ml):\d+(?::\d+)?\b|^\[\d{4}-\d{2}-\d{2}"
);
regex_static!(
    BOX_LINE_RE,
    r"\+[-=]{2,}\+|┌|┐|└|┘|├|┤|┬|┴|┼|╔|╗|╚|╝|─{2,}|│"
);
regex_static!(ARROW_RE, r"-->|->|=>|<-|──|==>|⇒|→|←");
regex_static!(COMMENT_RE, r"^\s*(?://|#(?:\s|!)|/\*|\*(?:\s|/)\*?/|--\s)");
regex_static!(SENTENCE_RE, r"[.!?。！？]\s*$");
regex_static!(
    PROGRESS_GLYPH_RE,
    r"^\s*(?:[•●○◐◑◒◓]|\.{2,}|…|⠋|⠙|⠹|⠸|⠼|⠴|⠦|⠧|⠇|⠏|\[\s*\]|\d+/\d+)"
);
regex_static!(CARET_RE, r"^\s*[\^~↑↓⟩>]|^\s*(?:├|└|│|╰|╭)");
regex_static!(PATH_TOKEN_RE, r#"(?:^|[\s`'"(])(?:[\w.-]+/)+[\w.-]+"#);
regex_static!(
    FILE_LINE_RE,
    r"\b[\w./-]+\.(?:rs|ts|tsx|js|mjs|py|c|cc|cpp|h|hpp|go|sql|tla|md|json|toml|ya?ml):\d+"
);
regex_static!(
    CODE_KW_RE,
    r"(?i)\b(?:fn|def|func|function|class|import|const|let|return|if|for|while|struct|impl|select|from|where|package|include|pub|static|void|int|bool|match|async|await|export|new)\b"
);
regex_static!(STEP_NUM_RE, r"\bstep\s+\d+\s*/\s*\d+|\b\d+\s*/\s*\d+\b");
regex_static!(
    SNAKE_CAMEL_RE,
    r"\b(?:[a-z]+_[a-z0-9_]+|[a-z]+[A-Z][A-Za-z0-9]+)\b"
);
regex_static!(WORD_RE, r"[A-Za-z][A-Za-z0-9_]{2,}");
regex_static!(TABLE_EXTRA_RE, r"\s\|\s|\|\s*:?-{2,}");
regex_static!(GLYPH_CHECK_RE, r"^(?:[✓✔✗✘×○◐☐◻◼])\s+");
regex_static!(PLUS_MINUS_DASH_RE, r"^-\s*[-|+]");
regex_static!(PLUS_MINUS_PLUS_RE, r"^\+\s*[-|+]");
regex_static!(QUOTE_RE, r"^\s*>");
regex_static!(INDENTED_RE, r"^(?: {2,}|\t)");
regex_static!(CSV_NUM_RE, r"^-?\d+(?:\.\d+)?%?$");
regex_static!(
    MD_MARKUP_RE,
    r#"(?:\*\*|`[^`]+`|^#{1,6}\s|\[[^\]]+\]\([^)]+\)|^\s*>\s|^\s*[-*+]\s|^\s*\d+[.)]\s)"#
);
regex_static!(MD_HEADING_RE, r"^#{1,6}\s");
regex_static!(MD_LINK_RE, r"!?\[[^\]]*\]\([^)]+\)");
regex_static!(MD_EMPHASIS_RE, r"\*\*|__|`[^`]+`|(?:^|\s)\*[^*\s][^*]*\*");
regex_static!(
    EXIT_CODE_RE,
    r"(?i)\bexit(?: code)?[= :]\d+|status[=: ]\d+\b"
);
regex_static!(KV_SECTION_RE, r"^\[[A-Za-z0-9_.-]{1,40}\]$");
regex_static!(CONFLICT_RE, r"^(?:<<<<<<<|=======|>>>>>>>)");
regex_static!(SHELL_PROMPT_RE, r"^\s*\$\s+\S|^\s*\w+@[\w.-]+[:~]");
regex_static!(TREE_GLYPH_RE, r"^[\s│├└┌┐┘┤┬┴┼╭╮╰╯]*[├└│─]");
regex_static!(BOX_DRAW_RE, r"[┌┐└┘├┤┬┴┼╔╗╚╝╭╮╰╯─━│┃┄┅]");
regex_static!(
    KW_RUST_A_RE,
    r"\b(?:fn |let (?:mut )?|pub (?:fn|struct|enum|use|mod|type)|impl |use [a-z_]+::|match |trait |struct |enum )"
);
regex_static!(
    KW_RUST_B_RE,
    r"\.unwrap\(|\b(?:Some|None|Ok|Err)\(|&mut |&str\b|::|->\s*(?:Self|Result|Option|u\d+|String)"
);
regex_static!(
    KW_JS_A_RE,
    r"\b(?:const |let |var |function |export |async |await |interface |type |readonly |=>|require\(|console\.|document\.|window\.|Promise<|new [A-Z])"
);
regex_static!(
    KW_JS_B_RE,
    r#":\s*(?:string|number|boolean)\b|import\s+\{[^}]+\}\s+from\s+['\"]"#
);
regex_static!(
    KW_PY_A_RE,
    r"^\s*(?:def |class |import |from .* import |async def |@\w+)"
);
regex_static!(KW_PY_B_RE, r"\b(?:self|None|True|False|print\(|len\()");
regex_static!(PY_SEMI_RE, r";\s*$");
regex_static!(
    JAVA_ANNOTATION_RE,
    r"^@(?:Override|Deprecated|SuppressWarnings|FunctionalInterface|Nullable|NotNull)\b"
);
regex_static!(
    KW_C_RE,
    r"^#include|^#define|^#pragma|\b(?:uint\d+_t|int\d+_t|size_t|malloc|printf|struct |typedef|NULL)\b"
);
regex_static!(
    KW_GO_RE,
    r"^\s*(?:package |func |defer |go func|range )|:=|\bfmt\.|\bstrings\.|\berr != nil\b|\bmake\(|\bchan\s"
);
regex_static!(
    KW_SH_A_RE,
    r"^#!/|^\s*(?:set -e|echo |printf |export |fi$|done$|esac$|then$|do$)"
);
regex_static!(KW_SH_B_RE, r"\$\{?[A-Za-z_][A-Za-z0-9_]*\}?");
regex_static!(
    KW_SQL_RE,
    r"\b(?:SELECT|INSERT|UPDATE|DELETE|CREATE|ALTER|DROP|FROM|WHERE|JOIN|GROUP BY|ORDER BY|LIMIT)\b"
);
regex_static!(
    KW_TLA_RE,
    r"\b(?:MODULE|EXTENDS|VARIABLES?|CONSTANTS?|THEOREM|LEMMA|ASSUME|PROOF|QED|UNCHANGED|ENABLED)\b|\\in|===="
);
regex_static!(
    KW_HTML_RE,
    r#"</?(?:div|span|section|main|html|head|body|link|meta|button|input|ul|li|a|p|h[1-6]|table|tr|td|th|script|style|svg|form|label|img|header|footer|nav|article|title)\b[^>]*>|<!DOCTYPE|\bclass=["']"#
);
regex_static!(
    KW_JAVA_RE,
    r"\b(?:public|private|protected)\s+(?:final\s+)?(?:class|interface|record|enum|void|static|int|long|boolean|double|String|[A-Z]\w*)|\bSystem\.out\b|\bimport\s+java\.|\bpackage\s+[a-z][a-z0-9_.]*;|@Override\b|\bthrows\s+[A-Z]|\b(?:extends|implements)\s+[A-Z]|\bString\[\]|\b(?:List|Map|Set|Optional|ArrayList|HashMap)"
);
regex_static!(JSON_SHAPE_A_RE, r#""\s*:"#);
regex_static!(JSON_SHAPE_B_RE, r#"^\s*\[\s*[{\["\d-]"#);
regex_static!(CHART_SERIES_RE, r#""series"\s*:"#);
regex_static!(CHART_VALUES_RE, r#""(?:values|labels)"\s*:"#);
regex_static!(NUMBER_TOKEN_RE, r"(?:^|[\s(=,:\[\-])\d+(?:\.\d+)?");
regex_static!(BOUNDARY_NEXT_RE, r"[\s),.:;\]%]");

fn q(v: f64) -> u8 {
    if !v.is_finite() {
        return 0;
    }
    let n = v.round();
    if n < 0.0 {
        0
    } else if n > 255.0 {
        255
    } else {
        n as u8
    }
}

fn ratio_q(hits: usize, total: usize) -> u8 {
    if total > 0 {
        q((hits as f64 / total as f64) * 255.0)
    } else {
        0
    }
}

fn js_len(value: &str) -> usize {
    value.encode_utf16().count()
}

fn is_diff_line(t: &str) -> bool {
    let mut chars = t.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if first != '+' && first != '-' {
        return false;
    }
    let rest = chars.as_str();
    if rest.is_empty() {
        return true;
    }
    let Some(next) = rest.chars().next() else {
        return false;
    };
    !next.is_whitespace() && !matches!(next, '|' | '#' | '>')
}

fn is_plus_minus_line(t: &str) -> bool {
    let mut chars = t.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if first != '+' && first != '-' {
        return false;
    }
    let rest = chars.as_str();
    if rest.starts_with("--") || rest.starts_with("++") {
        return false;
    }
    if PLUS_MINUS_DASH_RE.is_match(rest) || PLUS_MINUS_PLUS_RE.is_match(rest) {
        return false;
    }
    true
}

fn fnv1a(word: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for byte in word.bytes() {
        h ^= u32::from(byte);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn count_number_tokens(t: &str) -> usize {
    let mut count = 0usize;
    for m in NUMBER_TOKEN_RE.find_iter(t) {
        let matched = m.as_str();
        let digits_start = matched
            .char_indices()
            .find(|(_, ch)| ch.is_ascii_digit())
            .map(|(idx, _)| idx)
            .unwrap_or(matched.len());
        let rest_start = m.start() + digits_start;
        let rest = &t[rest_start..];
        let mut end = 0usize;
        let mut chars = rest.chars();
        if let Some(first) = chars.next() {
            if first.is_ascii_digit() {
                end += first.len_utf8();
                while let Some(ch) = rest[end..].chars().next() {
                    if ch.is_ascii_digit() {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if rest[end..].starts_with('.') {
                    let after_dot = &rest[end + 1..];
                    if after_dot
                        .chars()
                        .next()
                        .is_some_and(|ch| ch.is_ascii_digit())
                    {
                        end += 1;
                        while let Some(ch) = rest[end..].chars().next() {
                            if ch.is_ascii_digit() {
                                end += ch.len_utf8();
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
        }
        if end == 0 {
            continue;
        }
        let after = &rest[end..];
        if after.is_empty()
            || after
                .chars()
                .next()
                .is_some_and(|ch| BOUNDARY_NEXT_RE.is_match(&ch.to_string()))
        {
            count += 1;
        }
    }
    count
}

/// Strip ANSI escapes, control bytes, zero-width/bidi controls, normalize
/// line endings, trim trailing spaces and collapse 3+ blank lines. Mirrors
/// Relay's `sanitizeAutoUiText` exactly; visible content is never altered.
pub fn sanitize_text(raw: &str) -> String {
    let mut s = ANSI_OSC.replace_all(raw, "").into_owned();
    s = ANSI_CSI.replace_all(&s, "").into_owned();
    s = ANSI_ESC.replace_all(&s, "").into_owned();
    s = s
        .chars()
        .filter(|ch| {
            let n = *ch as u32;
            !(n <= 0x08
                || n == 0x0b
                || n == 0x0c
                || (0x0e..=0x1f).contains(&n)
                || n == 0x7f
                || n == 0x85
                || (0x200b..=0x200f).contains(&n)
                || (0x202a..=0x202e).contains(&n)
                || (0x2060..=0x2064).contains(&n)
                || n == 0xfeff)
        })
        .collect();
    s = s.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed: Vec<String> = s
        .split('\n')
        .map(|line| line.trim_end_matches([' ', '\t']).to_string())
        .collect();
    let joined = trimmed.join("\n");
    let mut out = String::with_capacity(joined.len());
    let mut newlines = 0usize;
    for ch in joined.chars() {
        if ch == '\n' {
            newlines += 1;
            if newlines <= 2 {
                out.push(ch);
            }
        } else {
            newlines = 0;
            out.push(ch);
        }
    }
    out
}

/// Port of Relay's 113-feature extractor (`auto-ui-features.ts`).
#[allow(
    clippy::too_many_lines,
    reason = "feature extraction mirrors Relay field by field"
)]
pub fn extract_features(raw: &str) -> Vec<u8> {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let all_lines: Vec<&str> = normalized.split('\n').collect();
    let mut start = 0usize;
    let mut end = all_lines.len();
    while start < end && all_lines[start].trim().is_empty() {
        start += 1;
    }
    while end > start && all_lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    let lines = &all_lines[start..end];
    let non_blank: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| !l.trim().is_empty())
        .collect();
    let nb = non_blank.len().max(1);
    let trimmed = normalized.trim();
    let trimmed_len = js_len(trimmed);
    let avg_len = non_blank.iter().map(|l| js_len(l)).sum::<usize>() as f64 / nb as f64;
    let max_len = non_blank.iter().map(|l| js_len(l)).max().unwrap_or(0);

    let mut pipe_lines = 0usize;
    let mut table_rows = 0usize;
    let mut table_sep = 0usize;
    let mut bullets = 0usize;
    let mut tasks = 0usize;
    let mut glyph_checks = 0usize;
    let mut ordered = 0usize;
    let mut kv_colon = 0usize;
    let mut kv_eq = 0usize;
    let mut diff_head = 0usize;
    let mut diff_line = 0usize;
    let mut hunks = 0usize;
    let mut plus_minus = 0usize;
    let mut json_key = 0usize;
    let mut quotes = 0usize;
    let mut indented = 0usize;
    let mut tabs = 0usize;
    let mut ts_lines = 0usize;
    let mut elapsed = 0usize;
    let mut sev_err = 0usize;
    let mut sev_warn = 0usize;
    let mut sev_ok = 0usize;
    let mut log_level = 0usize;
    let mut box_lines = 0usize;
    let mut arrows = 0usize;
    let mut comments = 0usize;
    let mut sentences = 0usize;
    let mut boxes = 0usize;
    let mut progress = 0usize;
    let mut carets = 0usize;
    let mut csv_num = 0usize;
    let mut md_markup = 0usize;
    let mut digits = 0usize;
    let mut cjk = 0usize;
    let mut code_chars = 0usize;
    let mut short_lines = 0usize;
    let mut long_lines = 0usize;
    let mut parens = 0usize;
    let mut brackets = 0usize;
    let mut quote_chars = 0usize;
    let mut equals_ch = 0usize;
    let mut colon_ch = 0usize;
    let mut comma_ch = 0usize;
    let mut semi_ch = 0usize;
    let mut slash_ch = 0usize;
    let mut under_ch = 0usize;
    let mut hyphen_ch = 0usize;
    let mut code_kw = 0usize;
    let mut md_heading = 0usize;
    let mut md_link = 0usize;
    let mut md_emphasis = 0usize;
    let mut file_line = 0usize;
    let mut exit_code = 0usize;
    let mut kv_section = 0usize;
    let mut conflicts = 0usize;
    let mut shell_prompt = 0usize;
    let mut tree_glyph = 0usize;
    let mut box_draw = 0usize;
    let mut pct = 0usize;
    let mut path_tokens = 0usize;
    let mut number_tokens = 0usize;
    let mut snake_camel = 0usize;
    let mut step_nums = 0usize;
    let mut kw_rust = 0usize;
    let mut kw_js = 0usize;
    let mut kw_py = 0usize;
    let mut kw_c = 0usize;
    let mut kw_go = 0usize;
    let mut kw_sh = 0usize;
    let mut kw_sql = 0usize;
    let mut kw_tla = 0usize;
    let mut kw_html = 0usize;
    let mut kw_java = 0usize;
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut dup = 0usize;
    let mut word_buckets = [0usize; WORD_BUCKETS];
    let mut total_words = 0usize;

    for line in lines {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let prev = *seen.get(t).unwrap_or(&0);
        if prev > 0 {
            dup += 1;
        }
        seen.insert(t, prev + 1);
        let tlen = js_len(t);
        if tlen <= 20 {
            short_lines += 1;
        }
        if tlen >= 80 {
            long_lines += 1;
        }
        if line.contains('|') {
            pipe_lines += 1;
        }
        if t.contains('|') && (t.starts_with('|') || t.ends_with('|') || TABLE_EXTRA_RE.is_match(t))
        {
            table_rows += 1;
        }
        if SEP_RE.is_match(t) && t.contains('-') {
            table_sep = 1;
        }
        if BULLET_RE.is_match(line) {
            bullets += 1;
        }
        if TASK_RE.is_match(line) {
            tasks += 1;
        }
        if GLYPH_CHECK_RE.is_match(t) {
            glyph_checks += 1;
        }
        if ORDERED_RE.is_match(line) {
            ordered += 1;
        }
        if KV_COLON_RE.is_match(line) {
            kv_colon += 1;
        }
        if KV_EQ_RE.is_match(line) {
            kv_eq += 1;
        }
        if DIFF_HEAD_RE.is_match(t) {
            diff_head += 1;
        }
        if HUNK_RE.is_match(t) {
            hunks += 1;
        }
        if !t.contains('|') && is_diff_line(t) {
            diff_line += 1;
        }
        if is_plus_minus_line(t) {
            plus_minus += 1;
        }
        if JSON_KEY_RE.is_match(line) {
            json_key += 1;
        }
        if QUOTE_RE.is_match(line) {
            quotes += 1;
        }
        if INDENTED_RE.is_match(line) {
            indented += 1;
        }
        if line.contains('\t') {
            tabs += 1;
        }
        if TIMESTAMP_RE.is_match(t) {
            ts_lines += 1;
        }
        if ELAPSED_RE.is_match(t) {
            elapsed += 1;
        }
        if SEV_ERR_RE.is_match(t) {
            sev_err += 1;
        }
        if SEV_WARN_RE.is_match(t) {
            sev_warn += 1;
        }
        if SEV_OK_RE.is_match(t) {
            sev_ok += 1;
        }
        if LOG_LEVEL_RE.is_match(t) {
            log_level += 1;
        }
        if BOX_LINE_RE.is_match(t) {
            box_lines += 1;
        }
        if ARROW_RE.is_match(t) {
            arrows += 1;
        }
        if COMMENT_RE.is_match(line) {
            comments += 1;
        }
        if SENTENCE_RE.is_match(t) {
            sentences += 1;
        }
        if PROGRESS_GLYPH_RE.is_match(line) {
            progress += 1;
        }
        if CARET_RE.is_match(line) {
            carets += 1;
        }
        if t.contains(',') {
            let fields: Vec<&str> = t
                .split(',')
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .collect();
            if fields.len() >= 2 {
                let nums = fields.iter().filter(|f| CSV_NUM_RE.is_match(f)).count();
                if nums >= fields.len().div_ceil(2) && nums >= 1 {
                    csv_num += 1;
                }
            }
        }
        if MD_MARKUP_RE.is_match(t) {
            md_markup += 1;
        }
        if MD_HEADING_RE.is_match(t) {
            md_heading += 1;
        }
        if MD_LINK_RE.is_match(t) {
            md_link += 1;
        }
        if MD_EMPHASIS_RE.is_match(t) {
            md_emphasis += 1;
        }
        if FILE_LINE_RE.is_match(t) {
            file_line += 1;
        }
        if EXIT_CODE_RE.is_match(t) {
            exit_code += 1;
        }
        if KV_SECTION_RE.is_match(t) {
            kv_section += 1;
        }
        if CONFLICT_RE.is_match(t) {
            conflicts += 1;
        }
        if SHELL_PROMPT_RE.is_match(line) {
            shell_prompt += 1;
        }
        if TREE_GLYPH_RE.is_match(line) {
            tree_glyph += 1;
        }
        if BOX_DRAW_RE.is_match(line) {
            box_draw += 1;
        }
        if t.contains('%') {
            pct += 1;
        }
        if PATH_TOKEN_RE.is_match(t) {
            path_tokens += 1;
        }
        if STEP_NUM_RE.is_match(t) {
            step_nums += 1;
        }
        if CODE_KW_RE.is_match(t) {
            code_kw += 1;
        }
        if KW_RUST_A_RE.is_match(t) || KW_RUST_B_RE.is_match(t) {
            kw_rust += 1;
        }
        if KW_JS_A_RE.is_match(t) || KW_JS_B_RE.is_match(t) {
            kw_js += 1;
        }
        if (KW_PY_A_RE.is_match(line) && !PY_SEMI_RE.is_match(t) && !JAVA_ANNOTATION_RE.is_match(t))
            || KW_PY_B_RE.is_match(t)
        {
            kw_py += 1;
        }
        if KW_C_RE.is_match(t) {
            kw_c += 1;
        }
        if KW_GO_RE.is_match(t) {
            kw_go += 1;
        }
        if KW_SH_A_RE.is_match(line) || KW_SH_B_RE.is_match(t) {
            kw_sh += 1;
        }
        if KW_SQL_RE.is_match(t) {
            kw_sql += 1;
        }
        if KW_TLA_RE.is_match(t) {
            kw_tla += 1;
        }
        if KW_HTML_RE.is_match(t) {
            kw_html += 1;
        }
        if KW_JAVA_RE.is_match(t) {
            kw_java += 1;
        }

        for ch in t.chars() {
            if ch.is_ascii_digit() {
                digits += 1;
            }
            let cp = ch as u32;
            if (0x3040..=0x30ff).contains(&cp)
                || (0x3400..=0x9fff).contains(&cp)
                || (0xf900..=0xfaff).contains(&cp)
            {
                cjk += 1;
            }
            if matches!(
                ch,
                '{' | '}' | '(' | ')' | ';' | '=' | '<' | '>' | '[' | ']'
            ) {
                code_chars += 1;
            }
            if matches!(
                ch,
                '+' | '-'
                    | '|'
                    | '┌'
                    | '┐'
                    | '└'
                    | '┘'
                    | '├'
                    | '┤'
                    | '┬'
                    | '┴'
                    | '┼'
                    | '╔'
                    | '╗'
                    | '╚'
                    | '╝'
                    | '╭'
                    | '╮'
                    | '╰'
                    | '╯'
                    | '─'
                    | '│'
                    | '='
                    | '>'
                    | '<'
                    | '↔'
                    | '←'
                    | '→'
                    | '↑'
                    | '↓'
            ) {
                boxes += 1;
            }
            match ch {
                '(' | ')' => parens += 1,
                '[' | ']' => brackets += 1,
                '"' | '\'' | '`' => quote_chars += 1,
                '=' => equals_ch += 1,
                ':' => colon_ch += 1,
                ',' => comma_ch += 1,
                ';' => semi_ch += 1,
                '\\' | '/' => slash_ch += 1,
                '_' => under_ch += 1,
                '-' => hyphen_ch += 1,
                _ => {}
            }
        }
        if SNAKE_CAMEL_RE.is_match(t) {
            snake_camel += 1;
        }
        number_tokens += count_number_tokens(t);
        for m in WORD_RE.find_iter(t) {
            let lw = m.as_str().to_lowercase();
            total_words += 1;
            word_buckets[(fnv1a(&lw) % WORD_BUCKETS as u32) as usize] += 1;
        }
    }

    let non_space_q = {
        let joined: String = lines.concat();
        joined
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .map(char::len_utf16)
            .sum::<usize>()
            .max(1)
    };
    let t0 = normalized.trim();
    let json_shape = (t0.starts_with('{') || t0.starts_with('['))
        && (JSON_SHAPE_A_RE.is_match(t0) || JSON_SHAPE_B_RE.is_match(t0));
    let chart_spec_hint = CHART_SERIES_RE.is_match(t0) && CHART_VALUES_RE.is_match(t0);
    let json_array_shape =
        t0.starts_with('[') && t0.trim_start().starts_with('[') && t0.contains([']', '}']);
    let per_non_space = |n: usize| q((n as f64 / non_space_q as f64) * 255.0);
    let per_line = |n: usize| ratio_q(n, nb);

    let mut features = Vec::with_capacity(FEATURE_COUNT);
    features.push(q(((trimmed_len + 1) as f64).log2() * 24.0));
    features.push(q(((lines.len() + 1) as f64).log2() * 28.0));
    features.push(q(avg_len / 2.0));
    features.push(q(max_len as f64 / 2.0));
    features.push(per_line(pipe_lines));
    features.push(if table_sep > 0 { 255 } else { 0 });
    features.push(per_line(table_rows));
    features.push(per_line(bullets));
    features.push(per_line(tasks));
    features.push(per_line(glyph_checks));
    features.push(per_line(ordered));
    features.push(per_line(kv_colon));
    features.push(per_line(kv_eq));
    features.push(ratio_q(diff_head * 2 + diff_line, nb));
    features.push(per_line(hunks));
    features.push(per_line(plus_minus));
    features.push(if json_shape { 255 } else { 0 });
    features.push(per_line(json_key));
    features.push(per_line(quotes));
    features.push(per_line(indented));
    features.push(per_line(tabs));
    features.push(per_line(ts_lines));
    features.push(per_line(elapsed));
    features.push(per_line(sev_err));
    features.push(per_line(sev_warn));
    features.push(per_line(sev_ok));
    features.push(per_line(log_level));
    features.push(per_non_space(boxes));
    features.push(per_line(box_lines));
    features.push(q((arrows as f64 / nb as f64) * 110.0));
    features.push(per_non_space(code_chars));
    features.push(per_line(comments));
    features.push(per_line(sentences));
    features.push(per_non_space(cjk));
    features.push(per_non_space(digits));
    features.push(per_line(dup));
    features.push(per_line(progress));
    features.push(per_line(carets));
    features.push(per_line(csv_num));
    features.push(if chart_spec_hint { 255 } else { 0 });
    features.push(per_line(md_markup));
    features.push(per_line(short_lines));
    features.push(per_line(long_lines));
    features.push(per_non_space(parens));
    features.push(per_non_space(brackets));
    features.push(per_non_space(quote_chars));
    features.push(per_non_space(equals_ch));
    features.push(per_non_space(colon_ch));
    features.push(per_non_space(comma_ch));
    features.push(per_non_space(semi_ch));
    features.push(per_non_space(slash_ch));
    features.push(per_non_space(under_ch));
    features.push(per_non_space(hyphen_ch));
    features.push(per_line(code_kw));
    features.push(per_line(md_heading));
    features.push(per_line(md_link));
    features.push(per_line(md_emphasis));
    features.push(per_line(file_line));
    features.push(per_line(exit_code));
    features.push(per_line(kv_section));
    features.push(per_line(conflicts));
    features.push(if json_array_shape { 255 } else { 0 });
    features.push(per_line(shell_prompt));
    features.push(per_line(tree_glyph));
    features.push(per_line(box_draw));
    features.push(per_line(pct));
    features.push(per_line(path_tokens));
    features.push(per_line(number_tokens));
    features.push(per_line(snake_camel));
    features.push(if lines.len() == 1 { 255 } else { 0 });
    features.push(per_line(step_nums));
    features.push(per_line(kw_rust));
    features.push(per_line(kw_js));
    features.push(per_line(kw_py));
    features.push(per_line(kw_c));
    features.push(per_line(kw_go));
    features.push(per_line(kw_sh));
    features.push(per_line(kw_sql));
    features.push(per_line(kw_tla));
    features.push(per_line(kw_html));
    features.push(per_line(kw_java));
    let total_words = total_words.max(1);
    for bucket in word_buckets {
        features.push(q((bucket as f64 / total_words as f64).sqrt() * 255.0));
    }
    debug_assert_eq!(features.len(), FEATURE_COUNT);
    features
}

#[derive(Debug, Clone, Serialize)]
pub struct AutoUiPrediction {
    pub label: String,
    pub confidence: f32,
    pub margin: f32,
    pub entropy: f32,
    pub probabilities: Vec<f32>,
    pub reason: String,
}

fn round4(value: f64) -> f32 {
    ((value * 10000.0).round() / 10000.0) as f32
}

fn policy_to_auto(
    text: &str,
    prediction: policies::PolicyPrediction,
    labels: &[&str],
    mask_word_hash: bool,
) -> AutoUiPrediction {
    let mut features = extract_features(text);
    if mask_word_hash {
        for value in features.iter_mut().skip(WORD_HASH_START) {
            *value = 0;
        }
    }
    let k = labels.len();
    let winner = labels
        .iter()
        .position(|label| *label == prediction.label)
        .unwrap_or(0);
    let confidence = prediction.confidence.clamp(0.0, 0.9999);
    let rest = if k > 1 {
        (1.0 - confidence) / (k - 1) as f64
    } else {
        0.0
    };
    let mut probabilities = Vec::with_capacity(k);
    let mut entropy = 0.0f64;
    for index in 0..k {
        let p = if index == winner { confidence } else { rest };
        if p > 1e-12 {
            entropy -= p * p.ln();
        }
        probabilities.push(p as f32);
    }
    let max_entropy = ((k.max(2)) as f64).ln();
    let normalized = if max_entropy > 0.0 {
        (entropy / max_entropy).clamp(0.0, 1.0)
    } else {
        0.0
    };
    AutoUiPrediction {
        label: prediction.label.to_string(),
        confidence: round4(confidence),
        margin: round4(prediction.margin.clamp(0.0, 1.0)),
        entropy: round4(normalized),
        probabilities,
        reason: prediction.reason,
    }
}

const BLOCK_LABELS: &[&str] = &[
    "prose",
    "table",
    "code",
    "diff",
    "log",
    "diagram",
    "kv",
    "checklist",
    "callout",
    "chart-data",
    "json",
    "trace-noise",
];
const LANG_LABELS: &[&str] = &[
    "rust", "js", "py", "c", "go", "sh", "sql", "tla", "json", "html", "java",
];
const LINK_LABELS: &[&str] = &["public", "restricted"];
const LINK_LAYOUT_LABELS: &[&str] = &["inline_compact", "standalone"];
const PROGRESS_STAGE_LABELS: &[&str] = &["research", "modify", "verify", "other"];
const TABLE_LAYOUT_LABELS: &[&str] = &["kv_rows", "native_table", "row_cards", "fallback_markdown"];
const LIST_LAYOUT_LABELS: &[&str] = &["nested_sections", "flat_list"];
const PRESENTATION_LABELS: &[&str] = &[
    "lead",
    "risk",
    "benefit",
    "metric",
    "verification",
    "action",
    "detail",
];

pub fn classify_block(raw: &str) -> AutoUiPrediction {
    let prediction = policies::classify_block_by_code(raw);
    policy_to_auto(raw, prediction, BLOCK_LABELS, false)
}

pub fn classify_code_language(raw: &str) -> AutoUiPrediction {
    let prediction = policies::classify_lang_by_code(raw);
    policy_to_auto(raw, prediction, LANG_LABELS, true)
}

#[derive(Debug, Clone, Serialize)]
pub struct LinkPrediction {
    pub label: String,
    pub confidence: f32,
    pub margin: f32,
    pub reason: String,
}

/// Classify Markdown table layout (`kv_rows`/`native_table`/`row_cards`/`fallback_markdown`).
pub fn classify_table_layout(raw: &str) -> LinkPrediction {
    let prediction = policies::classify_table_layout_by_code(raw);
    LinkPrediction {
        label: prediction.label.to_string(),
        confidence: round4(prediction.confidence),
        margin: round4(prediction.margin.clamp(0.0, 1.0)),
        reason: prediction.reason,
    }
}

/// Classify a section body as layered nested bullet groups or a flat list.
pub fn classify_list_layout(raw: &str) -> LinkPrediction {
    let prediction = policies::classify_list_layout_by_code(raw);
    LinkPrediction {
        label: prediction.label.to_string(),
        confidence: round4(prediction.confidence),
        margin: round4(prediction.margin.clamp(0.0, 1.0)),
        reason: prediction.reason,
    }
}

/// Classify execution progress stage (`research`/`modify`/`verify`/`other`).
pub fn classify_progress_stage(raw: &str) -> LinkPrediction {
    let prediction = policies::classify_progress_stage_by_code(raw);
    LinkPrediction {
        label: prediction.label.to_string(),
        confidence: round4(prediction.confidence),
        margin: round4(prediction.margin.clamp(0.0, 1.0)),
        reason: prediction.reason,
    }
}

/// Classify a section/card into an adaptive presentation role.
pub fn classify_presentation(raw: &str) -> LinkPrediction {
    let prediction = policies::classify_presentation_by_code(raw);
    LinkPrediction {
        label: prediction.label.to_string(),
        confidence: round4(prediction.confidence),
        margin: round4(prediction.margin.clamp(0.0, 1.0)),
        reason: prediction.reason,
    }
}

/// Concise header title (<=24 CJK / 48 ASCII chars) from Markdown lead text.
pub fn concise_title(raw: &str) -> String {
    policies::concise_title_by_code(raw, 24)
}

/// Markdown prose summary that skips tables, lists, headings and fences.
pub fn summary_from_markdown(raw: &str, fallback: &str) -> String {
    policies::summary_from_markdown_by_code(raw, fallback, 240)
}

/// Classify whether a link needs developer permission (`restricted`) or is `public`.
pub fn classify_link_permission(raw: &str) -> LinkPrediction {
    let prediction = policies::classify_link_by_code(raw);
    LinkPrediction {
        label: prediction.label.to_string(),
        confidence: round4(prediction.confidence),
        margin: round4(prediction.margin.clamp(0.0, 1.0)),
        reason: prediction.reason,
    }
}

/// Classify whether a link line places its button after text (`inline`) or alone (`standalone`).
pub fn classify_link_layout(raw: &str) -> LinkPrediction {
    let prediction = policies::classify_link_layout_by_code(raw);
    LinkPrediction {
        label: prediction.label.to_string(),
        confidence: round4(prediction.confidence),
        margin: round4(prediction.margin.clamp(0.0, 1.0)),
        reason: prediction.reason,
    }
}

pub fn model_info() -> Value {
    json!({
        "source": "auto-ui v3 pure-code heuristic policies (shared TS + Rust runtime)",
        "mode": "pure-code",
        "labels": BLOCK_LABELS,
        "langLabels": LANG_LABELS,
        "linkLabels": LINK_LABELS,
        "linkLayoutLabels": LINK_LAYOUT_LABELS,
        "progressStageLabels": PROGRESS_STAGE_LABELS,
        "tableLayoutLabels": TABLE_LAYOUT_LABELS,
        "listLayoutLabels": LIST_LAYOUT_LABELS,
        "presentationLabels": PRESENTATION_LABELS,
        "features": FEATURE_COUNT,
        "wordHashStart": WORD_HASH_START,
        "blockPolicyLoaded": true,
        "langPolicyLoaded": true,
    })
}

fn non_blank_lines(code: &str) -> Vec<&str> {
    code.split('\n')
        .filter(|line| !line.trim().is_empty())
        .collect()
}

pub fn looks_like_diff(code: &str) -> bool {
    let lines = non_blank_lines(code);
    if lines.len() < 2 {
        return false;
    }
    let mut head = 0usize;
    let mut hunk = 0usize;
    let mut plus = 0usize;
    let mut minus = 0usize;
    for raw in lines {
        let t = raw.trim();
        if DIFF_HEAD_RE.is_match(t)
            || t.starts_with("*** Begin Patch")
            || t.starts_with("*** End Patch")
        {
            head += 1;
        } else if HUNK_RE.is_match(t) {
            hunk += 1;
        } else if t.starts_with('+') && !t.starts_with("++") {
            plus += 1;
        } else if t.starts_with('-') && !t.starts_with("--") && !PLUS_MINUS_DASH_RE.is_match(t) {
            minus += 1;
        }
    }
    if head >= 1 && (plus + minus > 0 || hunk > 0) {
        return true;
    }
    hunk >= 1 && plus + minus > 0
}

pub fn looks_like_log(code: &str) -> bool {
    let lines = non_blank_lines(code);
    if lines.is_empty() {
        return false;
    }
    let mut sev = 0usize;
    let mut lvl = 0usize;
    for raw in lines {
        let t = raw.trim();
        if SEV_ERR_RE.is_match(t) || SEV_WARN_RE.is_match(t) || SEV_OK_RE.is_match(t) {
            sev += 1;
        }
        if LOG_LEVEL_RE.is_match(t) {
            lvl += 1;
        }
    }
    sev >= 1 || lvl >= 2
}

pub fn looks_like_diagram(code: &str) -> bool {
    let lines = non_blank_lines(code);
    if lines.len() < 2 {
        return false;
    }
    let box_re = Regex::new(r"[┌┐└┘├┤┬┴┼╔╗╚╝╭╮╰╯]").expect("box regex");
    let box_edge_re = Regex::new(r"[─│]").expect("edge regex");
    let ascii_box_re = Regex::new(r"\+[-=]{2,}\+").expect("ascii box regex");
    let tree_re = Regex::new(r"^\s*[├└│]").expect("tree regex");
    let arrow_re = Regex::new(r"-->|->|=>|──|==>|⇒|→").expect("arrow regex");
    let mut box_count = 0usize;
    let mut tree = 0usize;
    let mut arrow = 0usize;
    for raw in &lines {
        let t = raw.trim();
        if (box_re.is_match(t) && box_edge_re.is_match(t))
            || ascii_box_re.is_match(t)
            || (t.contains('|') && t.chars().filter(|c| matches!(c, '-' | '+')).count() >= 3)
        {
            box_count += 1;
        }
        if tree_re.is_match(raw) {
            tree += 1;
        }
        if arrow_re.is_match(t) {
            arrow += 1;
        }
    }
    if box_count >= 1 {
        return true;
    }
    if tree >= 2 {
        return true;
    }
    arrow >= 2 && lines.iter().all(|l| !SENTENCE_RE.is_match(l.trim()))
}

pub fn looks_like_code(code: &str) -> bool {
    let lines = non_blank_lines(code);
    if lines.len() < 2 {
        return false;
    }
    let text = lines.join("\n");
    let start_re = Regex::new(r"(?m)^\s*(?:fn |pub fn |def |class |function |const |let |var |import |#include|package |func |SELECT |FROM |WHERE |#!/)").expect("code start regex");
    let syntax_re = Regex::new(r"[{};]\s*$|=>|[=!<>]=|::|&&").expect("code syntax regex");
    let comment_re = Regex::new(r"(?m)^\s*(?://|#(?:\s|!)|/\*|\*)").expect("code comment regex");
    let prose_re = Regex::new(r"[.!?。！？]\s*$").expect("prose regex");
    let bracket_re = Regex::new(r"[{}();=]").expect("bracket regex");
    let mut cues = 0usize;
    if start_re.is_match(&text) {
        cues += 2;
    }
    if syntax_re.is_match(&text) {
        cues += 1;
    }
    if comment_re.is_match(&text) {
        cues += 1;
    }
    let prose_lines = lines
        .iter()
        .filter(|l| prose_re.is_match(l.trim()) && !bracket_re.is_match(l))
        .count();
    if (prose_lines as f64) >= lines.len() as f64 * 0.7 {
        return false;
    }
    cues >= 2
}

pub fn looks_like_noise(code: &str) -> bool {
    let lines = non_blank_lines(code);
    if lines.len() < 2 {
        return false;
    }
    let bullet_re = Regex::new(r"^\s*[-*+]\s+").expect("bullet regex");
    if lines.iter().all(|l| bullet_re.is_match(l)) {
        return false;
    }
    let ts_re = Regex::new(r"^(?:\+\d+(?:\.\d+)?s\b|\[\d{1,2}:\d{2}(?::\d{2})?(?:\.\d+)?\]|\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}|\d{2}:\d{2}:\d{2}\b)").expect("ts regex");
    let elapsed_re =
        Regex::new(r"\b\d+(?:\.\d+)?(?:s|ms|µs|us)\b|\b\d+%|=\d+\b").expect("elapsed regex");
    let progress_re =
        Regex::new(r"^\s*(?:[•●○◐◑◒◓]|\.{2,}|…|[\u{2800}-\u{28ff}])").expect("progress regex");
    let mut hits = 0usize;
    for raw in &lines {
        let t = raw.trim();
        if ts_re.is_match(t) || elapsed_re.is_match(t) || progress_re.is_match(raw) {
            hits += 1;
        }
    }
    if hits >= lines.len().div_ceil(2) {
        return true;
    }
    let set: BTreeSet<&str> = lines.iter().map(|l| l.trim()).collect();
    lines.len() >= 3 && set.len() <= lines.len().div_ceil(3)
}

pub fn looks_like_table(code: &str) -> bool {
    let lines = non_blank_lines(code);
    lines.len() >= 2
        && lines.iter().any(|l| l.trim().contains('|'))
        && lines
            .iter()
            .any(|l| SEP_RE.is_match(l.trim()) && l.contains('-'))
}

pub fn looks_like_kv(code: &str) -> bool {
    let lines = non_blank_lines(code);
    let kv_re = Regex::new(r"^(?:[-*]\s+)?([A-Za-z_][A-Za-z0-9_.-]{0,40})\s*([:=])\s*(.*)$")
        .expect("kv regex");
    let mut kv_count = 0usize;
    let mut raw_count = 0usize;
    for line in lines {
        let t = line.trim();
        if KV_SECTION_RE.is_match(t) || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        if let Some(caps) = kv_re.captures(t) {
            let value = caps.get(3).map(|m| m.as_str()).unwrap_or("");
            if !value.is_empty() {
                kv_count += 1;
                continue;
            }
        }
        raw_count += 1;
    }
    kv_count >= 2 && raw_count <= kv_count
}

pub fn looks_like_checklist(code: &str) -> bool {
    let lines = non_blank_lines(code);
    let box_re = Regex::new(r"^(?:[-*+]\s+)?\[([ xX])\]\s+(.*)$").expect("box regex");
    let glyph_re = Regex::new(r"^([✓✔✗✘×○◐☐◻◼])\s+(.*)$").expect("glyph regex");
    let mut matched = 0usize;
    let mut raw = 0usize;
    for line in lines {
        let t = line.trim();
        if box_re.is_match(t) || glyph_re.is_match(t) {
            matched += 1;
        } else {
            raw += 1;
        }
    }
    matched >= 2 && raw <= matched
}

pub fn looks_like_callout(code: &str) -> bool {
    let lines = non_blank_lines(code);
    !lines.is_empty() && lines.iter().all(|l| l.trim_start().starts_with('>'))
}

pub fn looks_like_json(code: &str) -> bool {
    serde_json::from_str::<Value>(code.trim()).is_ok()
}

pub fn looks_like_chart_data(code: &str) -> bool {
    if looks_like_json(code) {
        return CHART_SERIES_RE.is_match(code) && CHART_VALUES_RE.is_match(code);
    }
    let lines = non_blank_lines(code);
    lines.len() >= 2
        && lines.iter().all(|line| {
            let fields: Vec<&str> = line
                .split(',')
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .collect();
            fields.len() >= 2
                && fields.iter().filter(|f| CSV_NUM_RE.is_match(f)).count()
                    >= fields.len().div_ceil(2)
        })
}

/// Structural validation before dispatching a predicted label to a rich
/// Feishu renderer. Mirrors Relay's lossless contract: invalid predictions
/// fall back to safe Markdown.
pub fn validate_block(code: &str, label: &str) -> bool {
    match label {
        "diff" => looks_like_diff(code),
        "log" => looks_like_log(code),
        "diagram" => looks_like_diagram(code),
        "kv" => looks_like_kv(code),
        "checklist" => looks_like_checklist(code),
        "table" => looks_like_table(code),
        "chart-data" => looks_like_chart_data(code),
        "json" => looks_like_json(code),
        "callout" => looks_like_callout(code),
        "code" => looks_like_code(code),
        "trace-noise" => looks_like_noise(code),
        "prose" => true,
        _ => false,
    }
}

pub fn min_confidence(label: &str) -> f32 {
    match label {
        "diff" => 0.55,
        "log" => 0.55,
        "diagram" => 0.55,
        "kv" => 0.55,
        "checklist" => 0.5,
        "table" => 0.55,
        "chart-data" => 0.55,
        "json" => 0.58,
        "code" => 0.58,
        "callout" => 0.55,
        "trace-noise" => 0.5,
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct GoldenFile {
        samples: Vec<GoldenSample>,
        links: Vec<GoldenLink>,
        #[serde(rename = "linkLayout")]
        link_layout: Vec<GoldenLinkLayout>,
        titles: Vec<GoldenTitle>,
        #[serde(rename = "progressStages")]
        progress_stages: Vec<GoldenProgressStage>,
        #[serde(rename = "tableLayout")]
        table_layout: Vec<GoldenProgressStage>,
        #[serde(default)]
        presentation: Vec<GoldenProgressStage>,
        sanitize: String,
    }

    #[derive(Deserialize)]
    struct GoldenProgressStage {
        name: String,
        text: String,
        label: String,
        confidence: f32,
        margin: f32,
        reason: String,
    }

    #[derive(Deserialize)]
    struct GoldenTitle {
        name: String,
        #[serde(rename = "input")]
        input: String,
        expected: String,
    }

    #[derive(Deserialize)]
    struct GoldenLinkLayout {
        name: String,
        text: String,
        label: String,
        confidence: f32,
        margin: f32,
        reason: String,
    }

    #[derive(Deserialize)]
    struct GoldenLink {
        name: String,
        text: String,
        label: String,
        confidence: f32,
        margin: f32,
        reason: String,
    }

    #[derive(Deserialize)]
    struct GoldenSample {
        name: String,
        text: String,
        features: Vec<u8>,
        block: GoldenPred,
        lang: GoldenPred,
    }

    #[derive(Deserialize)]
    struct GoldenPred {
        label: String,
        confidence: f32,
        margin: f32,
        entropy: f32,
    }

    fn golden() -> GoldenFile {
        serde_json::from_str(include_str!("../../tests/golden.json")).expect("golden fixture JSON")
    }

    #[test]
    fn feature_extractor_matches_relay_golden_vectors() {
        let golden = golden();
        for sample in &golden.samples {
            let features = extract_features(&sample.text);
            assert_eq!(features.len(), FEATURE_COUNT);
            assert_eq!(
                features, sample.features,
                "feature mismatch for {}: {:?}",
                sample.name, sample.text
            );
        }
    }

    #[test]
    fn classifier_matches_relay_golden_predictions() {
        let golden = golden();
        for sample in &golden.samples {
            let block = classify_block(&sample.text);
            assert_eq!(
                block.label, sample.block.label,
                "block label {}",
                sample.name
            );
            assert!(
                (block.confidence - sample.block.confidence).abs() < 0.002,
                "block confidence {}: {} vs {}",
                sample.name,
                block.confidence,
                sample.block.confidence
            );
            assert!(
                (block.margin - sample.block.margin).abs() < 0.002,
                "block margin {}",
                sample.name
            );
            assert!(
                (block.entropy - sample.block.entropy).abs() < 0.002,
                "block entropy {}",
                sample.name
            );
            let lang = classify_code_language(&sample.text);
            assert_eq!(lang.label, sample.lang.label, "lang label {}", sample.name);
            assert!(
                (lang.confidence - sample.lang.confidence).abs() < 0.002,
                "lang confidence {}: {} vs {}",
                sample.name,
                lang.confidence,
                sample.lang.confidence
            );
            assert!(
                (lang.margin - sample.lang.margin).abs() < 0.002,
                "lang margin {}",
                sample.name
            );
            assert!(
                (lang.entropy - sample.lang.entropy).abs() < 0.002,
                "lang entropy {}",
                sample.name
            );
        }
    }

    #[test]
    fn link_permission_policy_matches_golden_vectors() {
        let golden = golden();
        assert!(golden.links.len() >= 10);
        for sample in &golden.links {
            let prediction = classify_link_permission(&sample.text);
            assert_eq!(
                prediction.label, sample.label,
                "link label {} ({})",
                sample.name, sample.text
            );
            assert!(
                (prediction.confidence - sample.confidence).abs() < 0.002,
                "link confidence {}: {} vs {}",
                sample.name,
                prediction.confidence,
                sample.confidence
            );
            assert!(
                (prediction.margin - sample.margin).abs() < 0.002,
                "link margin {}",
                sample.name
            );
            assert_eq!(
                prediction.reason, sample.reason,
                "link reason {}",
                sample.name
            );
        }
    }

    #[test]
    fn link_layout_policy_matches_golden_vectors() {
        let golden = golden();
        assert!(golden.link_layout.len() >= 5);
        for sample in &golden.link_layout {
            let prediction = classify_link_layout(&sample.text);
            assert_eq!(
                prediction.label, sample.label,
                "link layout {} ({})",
                sample.name, sample.text
            );
            assert!(
                (prediction.confidence - sample.confidence).abs() < 0.002,
                "link layout confidence {}: {} vs {}",
                sample.name,
                prediction.confidence,
                sample.confidence
            );
            assert!(
                (prediction.margin - sample.margin).abs() < 0.002,
                "link layout margin {}",
                sample.name
            );
            assert_eq!(
                prediction.reason, sample.reason,
                "link layout reason {}",
                sample.name
            );
        }
    }

    #[test]
    fn concise_title_matches_golden_vectors() {
        let golden = golden();
        assert!(golden.titles.len() >= 4);
        for sample in &golden.titles {
            let title = concise_title(&sample.input);
            assert_eq!(
                title, sample.expected,
                "concise title {} ({})",
                sample.name, sample.input
            );
        }
    }

    #[test]
    fn progress_stage_policy_matches_golden_vectors() {
        let golden = golden();
        assert!(golden.progress_stages.len() >= 4);
        for sample in &golden.progress_stages {
            let prediction = classify_progress_stage(&sample.text);
            assert_eq!(
                prediction.label, sample.label,
                "progress stage {} ({})",
                sample.name, sample.text
            );
            assert!(
                (prediction.confidence - sample.confidence).abs() < 0.002,
                "progress confidence {}",
                sample.name
            );
            assert!(
                (prediction.margin - sample.margin).abs() < 0.002,
                "progress margin {}",
                sample.name
            );
            assert_eq!(
                prediction.reason, sample.reason,
                "progress reason {}",
                sample.name
            );
        }
    }

    #[test]
    fn table_layout_policy_matches_golden_vectors() {
        let golden = golden();
        assert!(golden.table_layout.len() >= 5);
        for sample in &golden.table_layout {
            let prediction = classify_table_layout(&sample.text);
            assert_eq!(
                prediction.label, sample.label,
                "table layout {} ({})",
                sample.name, sample.text
            );
            assert!(
                (prediction.confidence - sample.confidence).abs() < 0.002,
                "table layout confidence {}",
                sample.name
            );
            assert_eq!(
                prediction.reason, sample.reason,
                "table layout reason {}",
                sample.name
            );
        }
    }

    #[test]
    fn presentation_policy_separates_adaptive_roles() {
        let samples = [
            ("lead", "结论\n已完成核心改动，摘要与交付结果如下。"),
            (
                "risk",
                "风险与回滚\n严重：旧队列阻塞导致写入失败，需立即回滚。",
            ),
            ("benefit", "收益\n延迟下降 35%，吞吐提升 20%，收益明显。"),
            ("metric", "指标\n| 项 | 值 |\n| --- | --- |\n| p99 | 12% |"),
            (
                "verification",
                "验证\n- cargo test 13/13 passed\n- readback 校验通过",
            ),
            (
                "action",
                "下一步\n- 请确认是否回滚\n- 跟进剩余待办与后续行动",
            ),
            ("detail", "详情\n背景说明与参考文档，变更历史记录如下。"),
            ("detail", ""),
        ];
        for (expected, text) in samples {
            let prediction = classify_presentation(text);
            assert_eq!(prediction.label, expected, "presentation for {text:?}");
            assert!(prediction.confidence >= 0.8);
            assert!(prediction.margin >= 0.0);
        }
    }

    #[test]
    fn presentation_policy_matches_golden_vectors() {
        let golden = golden();
        assert!(golden.presentation.len() >= 5);
        for sample in &golden.presentation {
            let prediction = classify_presentation(&sample.text);
            assert_eq!(
                prediction.label, sample.label,
                "presentation {} ({})",
                sample.name, sample.text
            );
            assert!(
                (prediction.confidence - sample.confidence).abs() < 0.002,
                "presentation confidence {}: {} vs {}",
                sample.name,
                prediction.confidence,
                sample.confidence
            );
            assert!(
                (prediction.margin - sample.margin).abs() < 0.002,
                "presentation margin {}",
                sample.name
            );
            assert_eq!(
                prediction.reason, sample.reason,
                "presentation reason {}",
                sample.name
            );
        }
    }

    #[test]
    fn concise_title_keeps_mixed_words_whole() {
        let title = concise_title(
            "已完成并上线到 d2：CF products 通知增强、失败自动 handoff、Kache 复用与回收；v23 迁移评估结论和方案见末尾，需要你确认后再动生产。",
        );
        assert!(title.contains("通知增强"), "{title}");
        assert!(!title.ends_with('通'), "{title}");
    }

    #[test]
    fn nested_bold_bullet_groups_are_layered_sections() {
        let body = "- **mirror 实测**（node00:7540）：\n  - 超时返回 error，rows=0\n  - cancel-to-stop 764ms\n- **TLA 建模**：\n  - baseline pass\n  - 6 mutations fail";
        assert_eq!(classify_list_layout(body).label, "nested_sections");
        assert_eq!(classify_list_layout("- plain\n- flat").label, "flat_list");
    }

    #[test]
    fn structured_lists_stay_prose_and_summary_skips_structural_blocks() {
        let bullets = "- d2 CF velox focused：`suite` 通过 88 个测试，1/1 ctest passed。\n- Gateway `NativeLoaderSuite`：13/13 passed，`BUILD SUCCESS`。";
        assert_eq!(classify_block(bullets).label, "prose");
        let mixed = "| 仓库 | 分支 |\n| --- | --- |\n| tide/velox | main |\n\n已刷新原生引擎并完成 Gateway 验证。";
        assert_eq!(
            summary_from_markdown(mixed, ""),
            "已刷新原生引擎并完成 Gateway 验证。"
        );
        assert_eq!(
            summary_from_markdown(
                "## 交付结果\n\n| a | b |\n| --- | --- |\n| 1 | 2 |",
                "fallback"
            ),
            "fallback"
        );
    }

    #[test]
    fn sanitizer_strips_ansi_and_controls() {
        let golden = golden();
        let input = &golden.samples.last().expect("sample").text;
        assert_eq!(sanitize_text(input), golden.sanitize);
        assert_eq!(sanitize_text("a\u{200b}b\r\nc  "), "ab\nc");
        assert_eq!(sanitize_text("a\n\n\n\nb"), "a\n\nb");
    }

    #[test]
    fn structural_validation_guards_rich_labels() {
        assert!(validate_block(
            "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b",
            "diff"
        ));
        assert!(!validate_block("just a paragraph\nwith two lines", "diff"));
        assert!(validate_block("{\"a\": 1}", "json"));
        assert!(!validate_block("{oops", "json"));
        assert!(validate_block("- [x] a\n- [ ] b", "checklist"));
        assert!(!validate_block("- [x] only one", "checklist"));
        assert!(validate_block("> note\n> second", "callout"));
        assert!(validate_block("chat_id: oc_1\nstate: ready", "kv"));
        assert_eq!(model_info()["mode"], "pure-code");
        assert!(model_info()["blockPolicyLoaded"].as_bool().unwrap_or(false));
    }
}
