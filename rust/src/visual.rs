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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_interpolates_and_clamps() {
        assert_eq!(gradient_hex(GradientKind::Progress, 0.0), "#7fa8c9");
        assert_eq!(gradient_hex(GradientKind::Progress, 1.0), "#0071e3");
        assert_eq!(gradient_hex(GradientKind::Progress, f32::NAN), "#7fa8c9");
        assert_eq!(gradient_hex(GradientKind::Alert, 2.0), "#c24a4a");
        assert!(gradient_rgb(GradientKind::TimeSeries, 0.5).1 > 120);
        assert_eq!(
            gradient_rgba(GradientKind::Progress, 0.5, 0.5),
            "rgba(74,148,206,0.500)"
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
