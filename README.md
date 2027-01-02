# auto-ui

## Goal

Structured, clearly layered, and WYSIWYG: what the user sees is what the data says.
Every block is rendered losslessly into the right rich component, with a safe
Markdown/code fallback on low confidence or invalid structure.

## Purpose

Shared **Auto-UI** core for routing arbitrary Markdown/text blocks into lossless rich UI:
a 113-feature extractor, text sanitizer, a 12-class block router, an 11-class
code-language detector, a 2-class link-permission policy, a 2-class link-layout policy,
a concise header-title policy and a 4-class progress-stage policy. One training
pipeline and one model artifact, with TypeScript and Rust runtimes that share
the same golden fixture.

```text
raw text / Markdown block
          │
          ▼
  sanitizeAutoUiText            strip ANSI, controls, zero-width, CR, blank noise
          │
          ▼
  113 integer features          layout / symbols / logs / diagrams / code cues / word-hash
          │
          ├── block policy      12 classes: pure-code Heuristic-Learning rules (classifyBlockByCode)
          ├── language policy   11 classes: pure-code Heuristic-Learning rules (classifyLangByCode)
          └── link policy       2 classes: pure-code Heuristic-Learning rules (classifyLinkByCode)
          │
          ▼
  product renderer              Relay DOM components / lark-agent Feishu Card 2.0
          │
          ▼
  low confidence or invalid structure → lossless Markdown / code fallback
```

## Labels

| Model                 | Labels                                                                                                                                                                                                                               |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Block (12)            | `prose`, `table`, `code`, `diff`, `log`, `diagram`, `kv`, `checklist`, `callout`, `chart-data`, `json`, `trace-noise`                                                                                                                |
| Language (11)         | `rust`, `js`, `py`, `c`, `go`, `sh`, `sql`, `tla`, `json`, `html`, `java`                                                                                                                                                            |
| Link permission (2)   | `public`, `restricted` (internal/code/private host → requires developer audience)                                                                                                                                                    |
| Link layout (2)       | `inline_compact` (text + button adjacent on same row, auto widths, tight 2px gap, no line break), `standalone` (button only)                                                                                                         |
| Title policy          | concise header title (<=24 CJK / 48 ASCII chars) from heading/bold/lead clause                                                                                                                                                       |
| Summary policy        | prose-only summary; skips headings, fences, tables, lists, blockquotes and link-only lines                                                                                                                                           |
| Progress stage (4)    | `research`, `modify`, `verify`, `other` from full `tool · detail`                                                                                                                                                                    |
| Table layout (4)      | `kv_rows` (2-col with in-grid header), `native_table` (3-4 cols), `row_cards` (5+ cols), `fallback_markdown`                                                                                                                         |
| List layout (2)       | `nested_sections` (bold bullet groups with child bullets become layered section cards), `flat_list`                                                                                                                                  |
| Presentation role (7) | `lead` (hero result), `risk` (critical/warning alert), `benefit` (positive outcome), `metric` (numbers/tables), `verification` (tests/readback evidence), `action` (next steps/request), `detail` (collapsible background/reference) |

## Repository layout

```text
auto-ui/
├── auto-ui-features.ts      canonical 113-feature extractor + labels
├── auto-ui-core.ts          sanitizer + pure-code policy runtime (legacy model inference kept)
├── auto-ui-policies.ts      pure-code block/lang Heuristic-Learning policies
├── auto-ui-model.ts         generated TS block model
├── auto-ui-lang-model.ts    generated TS language model
├── models/                  generated canonical JSON models for non-TS runtimes
├── train/
│   ├── train.mjs            deterministic trainer (TS + JSON + metrics + --check)
│   ├── corpus.mjs           deterministic synthetic corpus
│   ├── pack-features.mjs    pack labeled text.jsonl into feature rows (no raw text)
│   └── data/real-features.jsonl.gz  anonymized real feature rows
├── rust/                    standalone crate `auto-ui` (same contract + golden tests)
│   └── src/visual.rs        gradient progress bars, sparkline cells + semantic tone palette
├── tests/golden.json        cross-language golden vectors
└── test/                    Node tests (model contract, golden parity, link policy, sanitizer)
```

## Consumers

### TypeScript / browser

Use as a git submodule inside your web source tree, then import:

```js
import { classifyAutoUiBlock, classifyCodeLanguage, sanitizeAutoUiText } from './vendor/auto-ui/auto-ui-core.js';
```

Relay embeds this repository at `web/src/lib/auto-ui` and maps labels to DOM
components in `web/src/lib/markdown.ts`.

### Rust

```toml
[dependencies]
auto-ui = { path = "vendor/auto-ui/rust" }
```

```rust
let prediction = auto_ui::classify_block(block);
let lang = auto_ui::classify_code_language(block);
let link = auto_ui::classify_link_permission(url_or_link_text);
let clean = auto_ui::sanitize_text(raw);
```

lark-agent embeds this repository at `vendor/auto-ui` and maps labels to Feishu
Card 2.0 primitives in `src/render.rs`. `auto_ui::visual::classify_tone` also
chooses semantic accent/paper colors (Neutral/Info/Positive/Warning/Critical)
so severe issues and good benefits get different low-saturation colors without
the renderer picking section colors by index.

## Use, validation and thresholds

1. Call `sanitizeAutoUiText` before rendering.
2. Classify each block with the block model; use the language model for code
   fences when confidence ≥ 0.3.
3. Your renderer owns a structural validator per label. Dispatch to a rich
   component only when `confidence >= min_confidence(label)` **and** the
   validator passes; otherwise fall back losslessly to Markdown/code.
4. Thresholds are renderer policy: Relay uses `AUTO_UI_FENCE_MIN` /
   `AUTO_UI_PROSE_MIN` in `markdown.ts`; lark-agent uses `min_confidence` plus
   `validate_block` in `src/render.rs`. The model and sanitizer stay shared.

## Build, test, retrain

```bash
npm ci
npm run build                         # tsc -> dist/
npm test                              # golden parity + sanitizer + model contract
npm run check                         # deterministic retrain check + quality gates
cargo test --manifest-path rust/Cargo.toml
```

See [TRAINING.md](TRAINING.md) for training your own Auto-UI model on a custom
corpus or real feature rows.

## UI correction feedback loop

Every UI correction must become a durable Auto-UI regression row, not a one-off
renderer patch:

```bash
npm run ui-correction -- --kind link_layout \
  --input "- MR：[https://code.byted.org/x](https://code.byted.org/x)" \
  --label inline_compact --note "compact adjacent row, no line break"
npm run check
```

- Rows live in `train/data/ui-corrections.jsonl`; supported kinds are
  `link_layout`, `link_permission`, `progress_stage`, `table_layout`, `list_layout` and `presentation` (policy labels above).
- `npm run check` evaluates every row against the current pure-code policies,
  generates holdout gates for link/layout corpora and fails on any miss.
- Fix the policy/corpus in the same change; golden vectors cover the TS/Rust
  contract.
