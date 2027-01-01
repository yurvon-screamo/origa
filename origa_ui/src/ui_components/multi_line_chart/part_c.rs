//! Part of `multi_line_chart.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn compute_global_bounds(lines: &[ChartLine]) -> (f64, f64) {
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
pub(crate) fn nice_step(raw: f64) -> f64 {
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
