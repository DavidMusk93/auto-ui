# Training your own Auto-UI model

The training pipeline is the same for every consumer: Relay's DOM renderer and
lark-agent's Feishu renderer both use the block + language models produced
here. Only the final rendering adapter and structural validators differ.

```text
your labeled blocks / code
          │
          ▼
  train/pack-features.mjs       text -> 113 integer features (raw text discarded)
          │
          ├── synthetic corpus  train/corpus.mjs (covers every label family + link permission hosts)
          └── real feature rows my-features.jsonl[.gz]
          │
          ▼
  auto-ui-policies.ts           active pure-code HL policies (block + language)
  train/train.mjs               legacy heuristic-ridge baseline trainer (for comparison only)
  train/bench-policies.mjs      pure-code policy holdout/latency/size benchmark
  train/metrics-gbdt-baseline.json  previous GBDT metrics kept for comparison
          │
          ├── auto-ui-model.ts / models/auto-ui-model.json
          ├── auto-ui-lang-model.ts / models/auto-ui-lang-model.json
          └── train/metrics.json
          │
          ▼
  npm run check + tests/golden.json + consumer renderer tests
```

## 1. Prepare labeled data

Define labeled text blocks as JSONL:

```json
{"text":"| a | b |\n| --- | --- |\n| 1 | 2 |","label":"table","kind":"b","split":"train"}
{"text":"fn main() { println!(\"hi\"); }","label":"rust","kind":"l","split":"holdout"}
```

- `kind: "b"` uses the 12 block labels; `kind: "l"` uses the 11 code-language labels; the link-permission corpus (`generateLinkCorpus`) uses `public` / `restricted` labels.
- Use at least a few hundred rows per label; keep **layout templates separated**
  between `train` and `holdout` so holdout means unseen structure, not unseen words.
- `source` is optional (`r`/`m`/`n`, default `r` for reporting only).

Pack into anonymized feature rows (safe to commit):

```bash
npm run build
node train/pack-features.mjs \
  --input my-blocks.jsonl \
  --output train/data/my-features.jsonl.gz
```

Only quantized vectors, labels, split and source are stored; raw text is never
written to the output.

## 2. Add real data or custom labels/corpus

- Real feature rows can replace/extend the bundled dataset:
  `train/data/real-features.jsonl.gz` or pass
  `node train/train.mjs --real path/to/features.jsonl[.gz]`.
- Synthetic corpus generators live in `train/corpus.mjs`. Add families or
  vocabulary there when your product has new surface patterns.
- UI corrections (permission, layout, title, progress stage, table layout, list layout, presentation role, tone) are regression data too: append to
  `train/data/ui-corrections.jsonl` (`npm run ui-correction -- --kind ...`),
  update the pure-code policy/corpus, and run `npm run check` + golden sync.
- To add a **new block label**, update `AUTO_UI_LABELS` in
  `auto-ui-features.ts`, the synthetic corpus, both renderer adapters, and the
  golden fixture; then retrain.
- To add a feature, update `auto-ui-features.ts` (single source), port it to
  `rust/src/lib.rs`, and refresh `tests/golden.json`.
- Relay's real-data collector is an example integration:
  `relay/web/auto-ui/harvest.mjs` (harvests repo Markdown, Relay state and nmem
  memories into the same `{k,h,s,y,x}` row format).

## 3. Train and check

```bash
node train/train.mjs                       # writes TS + JSON models + train/metrics.json
node train/train.mjs --real my-features.jsonl.gz
node train/train.mjs --out-dir custom-out  # custom artifact directory
node train/train.mjs --check               # assert committed artifacts reproduce
```

Quality gates in `train/train.mjs`:

| Gate                                     | Meaning                                                 |
| ---------------------------------------- | ------------------------------------------------------- |
| `blockSynthAccuracy` / `macroF1`         | unseen synthetic layout families                        |
| `blockRealAccuracy` / `macroF1`          | held-out real feature rows                              |
| `langSynthAccuracy` / `langRealAccuracy` | code-language detector                                  |
| model byte caps                          | keep browser payload tiny (block 260 KiB, lang 160 KiB) |

`train/metrics.json` records per-class precision/recall/F1, log-loss, ECE,
node counts, model hashes and temperatures. Models are deterministic for a
fixed dataset and parameters; `--check` fails if committed TS/JSON artifacts
do not reproduce.

## 4. Refresh golden parity and validate consumers

After retraining, regenerate `tests/golden.json` from the new TS runtime
(`npm run golden`, or add your own samples to `train/make-golden.mjs`) and run:

```bash
npm run check
npm test
cargo test --manifest-path rust/Cargo.toml
```

Then bump the submodule pointer in every consumer (Relay and lark-agent) and run
their tests. Keep renderer thresholds/validators in the consumer; the shared
contract is: sanitize → classify → confidence + structure validation → lossless
fallback on failure.
