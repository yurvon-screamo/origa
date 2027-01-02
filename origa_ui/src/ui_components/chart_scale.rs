//! Chart scale: value domain, axis formatting and label selection.
//!
//! compute_display_domain picks a nice-stepped domain with ticks for
//! the chart height; value_to_y maps values into it (with the inset
//! variant the polylines use); select_x_labels thins date labels to
//! the candidates that fit the width. Layout constants live here
//! because both the scale and the component position by them.

use super::multi_line_chart::ChartLine;

pub(super) const PADDING_LEFT: u32 = 64;
// Правое поле держит половину последней подписи: «29 окт» ≈58 ед. при
// объявленном font-size 16 и якоре middle.
pub(super) const PADDING_RIGHT: u32 = 56;
pub(super) const PADDING_BOTTOM: u32 = 48;
pub(super) const PADDING_TOP: u32 = 24;

// Declared explicitly: the previous underscore-named SVG attributes were
// ignored by the browser, so the effective size came from the UA stylesheet.
pub(super) const LABEL_FONT_SIZE: u32 = 16;
// IBM Plex Mono at 16 units advances ~0.6em per char. The longest date label
// is six chars («30 ноя») ≈58 units; 8 units of air keeps neighbours apart.
// The first point sits on PADDING_LEFT, where a centered label would cover the
// Y ticks, so it is never selected.
pub(super) const X_LABEL_HALF_WIDTH: f64 = 29.0;
pub(super) const X_LABEL_MIN_GAP: f64 = X_LABEL_HALF_WIDTH * 2.0 + 8.0;
pub(super) const MAX_LABEL_CANDIDATES: usize = 6;

pub(super) fn compute_global_bounds(lines: &[ChartLine]) -> (f64, f64) {
    let mut min_val = f64::INFINITY;
    let mut max_val = f64::NEG_INFINITY;

    for line in lines {
        for (_, v) in &line.data {
            min_val = min_val.min(*v);
            max_val = max_val.max(*v);
        }
    }

    if min_val == f64::INFINITY {
        min_val = 0.0;
        max_val = 1.0;
    }

    (min_val, max_val)
}

pub(super) fn format_axis_value(v: f64) -> String {
    if v >= 1000.0 {
        format!("{:.1}k", v / 1000.0)
    } else {
        format!("{:.0}", v)
    }
}

pub(super) fn format_axis_value_with_suffix(v: f64, suffix: &str) -> String {
    format!("{}{suffix}", format_axis_value(v))
}

/// Отображаемый домен графика (uwuwu#2263): единые «красивые» деления с
/// равным шагом питают подписи, линию и точки — раньше каждая из трёх
/// частей пересчитывала границы из сырого диапазона независимо.
pub(super) struct DisplayDomain {
    pub(super) low: f64,
    pub(super) high: f64,
    pub(super) ticks: Vec<f64>,
    pub(super) inset: f64,
}

pub(super) fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    let magnitude = 10f64.powf(raw.log10().floor());
    let normalized = raw / magnitude;
    let nice = if normalized <= 1.0 {
        1.0
    } else if normalized <= 2.0 {
        2.0
    } else if normalized <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * magnitude
}

pub(super) fn compute_display_domain(lines: &[ChartLine], chart_height: u32) -> DisplayDomain {
    let inset = (chart_height as f64 * 0.05).max(6.0);
    let (min_val, max_val) = compute_global_bounds(lines);
    let has_data = lines.iter().any(|line| !line.data.is_empty());
    if !has_data {
        return DisplayDomain {
            low: 0.0,
            high: 1.0,
            ticks: Vec::new(),
            inset,
        };
    }
    // Плоский ряд: одно деление в значении — исключение из общего правила
    // «деления на каждом шаге от границы до границы» (L3 ревью плана).
    if (max_val - min_val).abs() < f64::EPSILON {
        let step = if min_val.abs() < f64::EPSILON {
            1.0
        } else {
            nice_step(min_val.abs() / 4.0)
        };
        return DisplayDomain {
            low: min_val - step,
            high: min_val + step,
            ticks: vec![min_val],
            inset,
        };
    }
    let step = nice_step((max_val - min_val) / 4.0);
    let low = (min_val / step).floor() * step;
    let mut high = (max_val / step).ceil() * step;
    if high <= low {
        high = low + step;
    }
    let intervals = ((high - low) / step).round() as usize;
    let ticks = (0..=intervals)
        .map(|index| low + index as f64 * step)
        .collect();
    DisplayDomain {
        low,
        high,
        ticks,
        inset,
    }
}

/// Позиция значения по вертикали. `use_inset` — true для линии и точек
/// (внутренний прямоугольник с запасом от краёв области осей), false для
/// делений (крайние деления стоят на границах области осей).
pub(super) fn value_to_y(
    value: f64,
    domain: &DisplayDomain,
    chart_height: u32,
    use_inset: bool,
) -> f64 {
    let mut top = PADDING_TOP as f64;
    let mut bottom = PADDING_TOP as f64 + chart_height as f64;
    if use_inset {
        top += domain.inset;
        bottom -= domain.inset;
    }
    let range = (domain.high - domain.low).max(f64::EPSILON);
    let ratio = ((value - domain.low) / range).clamp(0.0, 1.0);
    bottom - ratio * (bottom - top)
}

/// Select X-axis ticks: cap the candidates by count, then thin them by gap.
/// The last point always stays; the first is never labelled unless it is the
/// only point, because a centered label at `PADDING_LEFT` covers the Y ticks.
pub(super) fn select_x_labels(labels: &[String], chart_width: u32) -> Vec<(f64, String)> {
    let count = labels.len();
    match count {
        0 => return Vec::new(),
        1 => {
            return vec![(
                PADDING_LEFT as f64 + chart_width as f64 / 2.0,
                labels[0].clone(),
            )];
        },
        _ => {},
    }

    let step_x = chart_width as f64 / (count - 1) as f64;
    let step = count.div_ceil(MAX_LABEL_CANDIDATES);
    let candidates: Vec<usize> = (0..count)
        .filter(|i| *i == count - 1 || (i % step == 0 && *i != 0))
        .collect();

    let mut kept: Vec<(f64, String)> = Vec::new();
    for i in candidates.into_iter().rev() {
        let x = PADDING_LEFT as f64 + i as f64 * step_x;
        if kept
            .first()
            .is_some_and(|(last_x, _)| last_x - x < X_LABEL_MIN_GAP)
        {
            continue;
        }
        kept.insert(0, (x, labels[i].clone()));
    }
    kept
}
