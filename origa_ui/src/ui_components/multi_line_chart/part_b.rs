//! Part of `multi_line_chart.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn compute_display_domain(lines: &[ChartLine], chart_height: u32) -> DisplayDomain {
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
/// Select X-axis ticks: cap the candidates by count, then thin them by gap.
/// The last point always stays; the first is never labelled unless it is the
/// only point, because a centered label at `PADDING_LEFT` covers the Y ticks.
pub(crate) fn select_x_labels(labels: &[String], chart_width: u32) -> Vec<(f64, String)> {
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
