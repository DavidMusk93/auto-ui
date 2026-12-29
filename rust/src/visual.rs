//! Shared visual primitives for compact progress and time-series rendering.
//!
//! These helpers are renderer-agnostic: they return gradient RGB/RGBA values,
//! clamped progress cells and sparkline cells. Product renderers map the
//! values to their own color tokens and primitives.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientKind {
    Progress,
    TimeSeries,
    Alert,
}

impl GradientKind {
    fn stops(self) -> &'static [(f32, (u8, u8, u8))] {
        match self {
            // Calm, low-saturation ramps that map to restrained native palettes.
            Self::Progress => &[
                (0.0, (0x7f, 0xa8, 0xc9)),
                (0.55, (0x4f, 0x94, 0xcc)),
                (1.0, (0x00, 0x71, 0xe3)),
            ],
            Self::TimeSeries => &[
                (0.0, (0x9a, 0x9e, 0xa6)),
                (0.5, (0x6c, 0x9f, 0xc4)),
                (1.0, (0x00, 0x71, 0xe3)),
            ],
            Self::Alert => &[
                (0.0, (0xd9, 0xa0, 0x66)),
                (0.55, (0xcf, 0x7a, 0x6a)),
                (1.0, (0xc2, 0x4a, 0x4a)),
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GradientCell {
    pub glyph: char,
    pub t: f32,
    pub filled: bool,
}

/// Clamp to [0, 1]; NaN and infinities map to 0.
pub fn clamp_unit(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// Interpolate a semantic gradient stop at `t`.
pub fn gradient_rgb(kind: GradientKind, t: f32) -> (u8, u8, u8) {
    let t = clamp_unit(t);
    let stops = kind.stops();
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let span = (t1 - t0).max(1e-6);
            let local = ((t - t0) / span).clamp(0.0, 1.0);
            return (
                lerp(c0.0, c1.0, local),
                lerp(c0.1, c1.1, local),
                lerp(c0.2, c1.2, local),
            );
        }
    }
    stops.last().map(|(_, color)| *color).unwrap_or((0, 0, 0))
}

/// Interpolate a semantic gradient stop as `#rrggbb`.
pub fn gradient_hex(kind: GradientKind, t: f32) -> String {
    let (r, g, b) = gradient_rgb(kind, t);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Interpolate a semantic gradient stop as an RGBA string for card style tokens.
pub fn gradient_rgba(kind: GradientKind, t: f32, alpha: f32) -> String {
    let (r, g, b) = gradient_rgb(kind, t);
    let alpha = clamp_unit(alpha);
    format!("rgba({r},{g},{b},{alpha:.3})")
}

/// Fixed-width gradient progress bar cells: filled cells get a progress
/// gradient by position, the remainder stays an unfilled grey track.
pub fn progress_cells(ratio: f32, width: usize) -> Vec<GradientCell> {
    let width = width.clamp(1, 64);
    let ratio = clamp_unit(ratio);
    let filled = ((ratio * width as f32).round() as usize).min(width);
    (0..width)
        .map(|index| {
            let t = if width <= 1 {
                ratio
            } else {
                index as f32 / (width - 1) as f32
            };
            GradientCell {
                glyph: if index < filled { '█' } else { '░' },
                t,
                filled: index < filled,
            }
        })
        .collect()
}

fn finite_values(values: &[f32]) -> Vec<f32> {
    values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .collect()
}

/// Resample arbitrary numeric values into fixed-width sparkline cells with a
/// time-series gradient by horizontal position. Empty/all-NaN input returns
/// an empty vector; a single value renders at mid height.
pub fn sparkline_cells(values: &[f32], width: usize) -> Vec<GradientCell> {
    let values = finite_values(values);
    if values.is_empty() {
        return Vec::new();
    }
    let width = width.clamp(1, 64);
    let min = values.iter().copied().fold(f32::INFINITY, f32::min);
    let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let range = max - min;
    let glyphs = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let mut out = Vec::with_capacity(width);
    for index in 0..width {
        let start = index * values.len() / width;
        let end = ((index + 1) * values.len() / width)
            .max(start + 1)
            .min(values.len());
        let bucket = &values[start..end];
        let value = if bucket.is_empty() {
            values[values.len().saturating_sub(1)]
        } else {
            bucket.iter().sum::<f32>() / bucket.len() as f32
        };
        let level = if range.abs() <= f32::EPSILON {
            0.5
        } else {
            clamp_unit((value - min) / range)
        };
        let glyph_index = (level * (glyphs.len() - 1) as f32).round() as usize;
        let t = if width <= 1 {
            0.5
        } else {
            index as f32 / (width - 1) as f32
        };
        out.push(GradientCell {
            glyph: glyphs[glyph_index.min(glyphs.len() - 1)],
            t,
            filled: true,
        });
    }
    out
}

/// Compact sparkline string without color metadata.
pub fn sparkline(values: &[f32], width: usize) -> String {
    sparkline_cells(values, width)
        .into_iter()
        .map(|cell| cell.glyph)
        .collect()
}

/// Semantic tone chosen by Auto-UI from text content. Product renderers map
/// the tone's accent/paper colors onto their native card tokens instead of
/// picking section colors by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Info,
    Positive,
    Warning,
    Critical,
}

/// Low-saturation accent + paper palette for a semantic tone. Light/dark
/// values are hex colors owned by Auto-UI so every renderer stays consistent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToneColors {
    pub accent_light: &'static str,
    pub accent_dark: &'static str,
    pub paper_light: &'static str,
    pub paper_dark: &'static str,
}

impl Tone {
    pub fn colors(self) -> ToneColors {
        match self {
            Self::Neutral => ToneColors {
                accent_light: "#1d1d1f",
                accent_dark: "#f5f5f7",
                paper_light: "#f9fafa",
                paper_dark: "#28282b",
            },
            Self::Info => ToneColors {
                accent_light: "#3b6ea8",
                accent_dark: "#80aadc",
                paper_light: "#e8edf3",
                paper_dark: "#212a36",
            },
            Self::Positive => ToneColors {
                accent_light: "#177f76",
                accent_dark: "#6cbeb5",
                paper_light: "#edf6f4",
                paper_dark: "#20302e",
            },
            Self::Warning => ToneColors {
                accent_light: "#a9651f",
                accent_dark: "#d9a066",
                paper_light: "#f8f1e7",
                paper_dark: "#332b22",
            },
            Self::Critical => ToneColors {
                accent_light: "#b42318",
                accent_dark: "#e58b84",
                paper_light: "#fbeeef",
                paper_dark: "#3a2426",
            },
        }
    }
}

const CRITICAL_TERMS: &[&str] = &[
    "严重",
    "致命",
    "故障",
    "失败",
    "报错",
    "错误",
    "崩溃",
    "阻塞",
    "中断",
    "不可用",
    "丢失",
    "数据丢失",
    "超时",
    "异常",
    "风险",
    "告警",
    "降级",
    "回滚",
    "溢出",
    "坏账",
    "critical",
    "fatal",
    "failure",
    "failed",
    "error",
    "blocked",
    "blockage",
    "corrupt",
    "outage",
    "incident",
    "broken",
    "down",
    "panic",
    "timeout",
    "overflow",
    "crash",
    "loss",
];
const WARNING_TERMS: &[&str] = &[
    "警告",
    "注意",
    "待处理",
    "隐患",
    "退化",
    "缓慢",
    "偏高",
    "延迟",
    "待确认",
    "未完成",
    "pending",
    "warning",
    "warn",
    "degraded",
    "risk",
    "slow",
    "elevated",
    "todo",
    "flaky",
    "canary",
    "partial",
];
const POSITIVE_TERMS: &[&str] = &[
    "收益",
    "提升",
    "改善",
    "成功",
    "完成",
    "恢复",
    "通过",
    "解决",
    "正常",
    "优化",
    "增长",
    "降低",
    "下降",
    "减少",
    "节省",
    "加速",
    "稳定",
    "可用",
    "已修复",
    "变快",
    "gain",
    "benefit",
    "improved",
    "improve",
    "success",
    "succeeded",
    "completed",
    "passed",
    "recovered",
    "resolved",
    "healthy",
    "faster",
    "reduced",
    "saved",
    "win",
    "wins",
];
const INFO_TERMS: &[&str] = &[
    "方案", "背景", "说明", "详情", "数据", "指标", "计划", "变更", "进展", "摘要", "配置", "info",
    "summary", "details", "context", "plan", "metrics", "data", "config", "note",
];
const NEGATIONS: &[&str] = &[
    "无异常",
    "无错误",
    "无失败",
    "无风险",
    "无告警",
    "没有错误",
    "没有异常",
    "没有失败",
    "未失败",
    "未报错",
    "no error",
    "no errors",
    "no failure",
    "no failures",
    "0 errors",
    "0 failures",
    "not failed",
    "zero errors",
];

fn matched_terms(text: &str, terms: &[&str]) -> usize {
    terms
        .iter()
        .filter(|term| text.contains(**term))
        .take(3)
        .count()
}

/// Classify text into a semantic tone. Input is lowercased and explicit
/// negations ("no errors", "无异常") are removed before matching.
pub fn classify_tone(text: &str) -> Tone {
    let mut lowered = text.to_lowercase();
    for negation in NEGATIONS {
        lowered = lowered.replace(negation, " ");
    }
    let critical = matched_terms(&lowered, CRITICAL_TERMS);
    let warning = matched_terms(&lowered, WARNING_TERMS);
    let positive = matched_terms(&lowered, POSITIVE_TERMS);
    let info = matched_terms(&lowered, INFO_TERMS);
    let critical_score = critical * 3;
    let warning_score = warning * 2;
    let positive_score = positive * 2;
    let info_score = info;
    if critical_score > 0 && critical_score >= positive_score && critical_score >= warning_score {
        Tone::Critical
    } else if positive_score > 0 && positive_score >= warning_score {
        Tone::Positive
    } else if warning_score > 0 {
        Tone::Warning
    } else if info_score > 0 {
        Tone::Info
    } else {
        Tone::Neutral
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_classifier_distinguishes_critical_positive_and_neutral() {
        assert_eq!(
            classify_tone("严重：旧队列阻塞导致写入失败，需立即回滚"),
            Tone::Critical
        );
        assert_eq!(
            classify_tone("Critical: write path blocked by queue overflow; roll back now"),
            Tone::Critical
        );
        assert_eq!(
            classify_tone("收益：延迟下降 35%，吞吐提升 20%，等待明显改善"),
            Tone::Positive
        );
        assert_eq!(
            classify_tone("Benefit: latency reduced 35% and throughput improved 20%"),
            Tone::Positive
        );
        assert_eq!(
            classify_tone("Warning: latency elevated, partial results pending"),
            Tone::Warning
        );
        assert_eq!(classify_tone("详情：配置说明与指标"), Tone::Info);
        assert_eq!(classify_tone("No errors in service log"), Tone::Neutral);
        assert_eq!(classify_tone("无异常，服务正常"), Tone::Positive);
        assert_eq!(classify_tone("plain neutral line"), Tone::Neutral);
        let critical = Tone::Critical.colors();
        assert_eq!(critical.accent_light, "#b42318");
        assert_eq!(critical.paper_light, "#fbeeef");
        assert_eq!(Tone::Positive.colors().accent_light, "#177f76");
        assert_eq!(Tone::Info.colors().accent_light, "#3b6ea8");
    }

    #[test]
    fn gradient_interpolates_and_clamps() {
        assert_eq!(gradient_hex(GradientKind::Progress, 0.0), "#7fa8c9");
        assert_eq!(gradient_hex(GradientKind::Progress, 1.0), "#0071e3");
        assert_eq!(gradient_hex(GradientKind::Progress, f32::NAN), "#7fa8c9");
        assert_eq!(gradient_hex(GradientKind::Alert, 2.0), "#c24a4a");
        assert!(gradient_rgb(GradientKind::TimeSeries, 0.5).1 > 120);
        assert_eq!(
            gradient_rgba(GradientKind::Progress, 0.5, 0.5),
            "rgba(83,150,204,0.500)"
        );
    }

    #[test]
    fn progress_cells_ratio_and_width_are_bounded() {
        let cells = progress_cells(0.5, 10);
        assert_eq!(cells.len(), 10);
        assert_eq!(cells.iter().filter(|cell| cell.filled).count(), 5);
        assert_eq!(cells[0].glyph, '█');
        assert_eq!(cells[9].glyph, '░');
        assert!(cells.last().unwrap().t == 1.0);
        assert_eq!(
            progress_cells(-1.0, 4).iter().filter(|c| c.filled).count(),
            0
        );
        assert_eq!(
            progress_cells(2.0, 4).iter().filter(|c| c.filled).count(),
            4
        );
        assert_eq!(progress_cells(0.5, 0).len(), 1);
        assert_eq!(progress_cells(f32::NAN, 1024).len(), 64);
    }

    #[test]
    fn sparkline_resamples_and_ignores_non_finite() {
        assert!(sparkline_cells(&[], 10).is_empty());
        let cells = sparkline_cells(&[1.0, f32::NAN, 5.0, 3.0, 8.0], 4);
        assert_eq!(cells.len(), 4);
        assert!(cells.iter().all(|cell| cell.filled));
        assert!(cells[3].t == 1.0);
        assert_eq!(sparkline(&[1.0, 2.0, 3.0], 3), "▁▅█");
        assert_eq!(sparkline(&[7.0], 2), "▅▅");
    }
}
