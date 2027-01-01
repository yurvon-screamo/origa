use leptos::prelude::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


const PADDING_LEFT: u32 = 64;
// Правое поле держит половину последней подписи: «29 окт» ≈58 ед. при
// объявленном font-size 16 и якоре middle.
const PADDING_RIGHT: u32 = 56;
const PADDING_BOTTOM: u32 = 48;
const PADDING_TOP: u32 = 24;

// Declared explicitly: the previous underscore-named SVG attributes were
// ignored by the browser, so the effective size came from the UA stylesheet.
const LABEL_FONT_SIZE: u32 = 16;
// IBM Plex Mono at 16 units advances ~0.6em per char. The longest date label
// is six chars («30 ноя») ≈58 units; 8 units of air keeps neighbours apart.
// The first point sits on PADDING_LEFT, where a centered label would cover the
// Y ticks, so it is never selected.
const X_LABEL_HALF_WIDTH: f64 = 29.0;
const X_LABEL_MIN_GAP: f64 = X_LABEL_HALF_WIDTH * 2.0 + 8.0;
const MAX_LABEL_CANDIDATES: usize = 6;

#[derive(Clone)]
pub struct ChartLine {
    pub data: Vec<(String, f64)>,
    pub color: String,
    pub label: String,
}

struct PolylineData {
    color: String,
    key: String,
    points_str: String,
}

struct CircleData {
    color: String,
    x: f64,
    y: f64,
    key: (i64, i64),
}


fn format_axis_value(v: f64) -> String {
    if v >= 1000.0 {
        format!("{:.1}k", v / 1000.0)
    } else {
        format!("{:.0}", v)
    }
}

fn format_axis_value_with_suffix(v: f64, suffix: &str) -> String {
    format!("{}{suffix}", format_axis_value(v))
}

/// Отображаемый домен графика (uwuwu#2263): единые «красивые» деления с
/// равным шагом питают подписи, линию и точки — раньше каждая из трёх
/// частей пересчитывала границы из сырого диапазона независимо.
struct DisplayDomain {
    low: f64,
    high: f64,
    ticks: Vec<f64>,
    inset: f64,
}



/// Позиция значения по вертикали. `use_inset` — true для линии и точек
/// (внутренний прямоугольник с запасом от краёв области осей), false для
/// делений (крайние деления стоят на границах области осей).
fn value_to_y(value: f64, domain: &DisplayDomain, chart_height: u32, use_inset: bool) -> f64 {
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


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_bounds_empty_input_falls_back_to_unit_range() {
        let (min, max) = compute_global_bounds(&[]);
        assert_eq!(min, 0.0);
        assert_eq!(max, 1.0);
    }

    #[test]
    fn global_bounds_spans_all_lines() {
        let lines = vec![
            ChartLine {
                data: vec![("a".into(), 5.0), ("b".into(), 20.0)],
                color: "#000".into(),
                label: "one".into(),
            },
            ChartLine {
                data: vec![("c".into(), 1.0)],
                color: "#111".into(),
                label: "two".into(),
            },
        ];
        let (min, max) = compute_global_bounds(&lines);
        assert_eq!(min, 1.0);
        assert_eq!(max, 20.0);
    }

    #[test]
    fn format_axis_value_below_thousand_keeps_integer() {
        assert_eq!(format_axis_value(250.4), "250");
        assert_eq!(format_axis_value(0.0), "0");
    }

    #[test]
    fn format_axis_value_thousand_and_above_uses_k_suffix() {
        assert_eq!(format_axis_value(1000.0), "1.0k");
        assert_eq!(format_axis_value(2500.0), "2.5k");
    }

    #[test]
    fn adjacent_tail_labels_are_thinned() {
        // Arrange
        let labels: Vec<String> = (0..12).map(|i| format!("{i} ноя")).collect();
        // Act
        // Assert: both the narrow (400) and wide (600) chart widths.
        for chart_width in [400, 600] {
            let selected = select_x_labels(&labels, chart_width);
            let xs: Vec<f64> = selected.iter().map(|(x, _)| *x).collect();
            assert!(xs.windows(2).all(|w| w[1] - w[0] >= X_LABEL_MIN_GAP));
            assert_eq!(selected.last().unwrap().1, "11 ноя");
        }
    }

    #[test]
    fn dense_dates_keep_a_minimum_gap_and_the_last_tick() {
        // Arrange
        let labels: Vec<String> = (0..18).map(|i| format!("{i} ноя")).collect();
        // Act
        // Assert: both the narrow (400) and wide (600) chart widths.
        for chart_width in [400, 600] {
            let selected = select_x_labels(&labels, chart_width);
            let xs: Vec<f64> = selected.iter().map(|(x, _)| *x).collect();
            assert!(xs.windows(2).all(|w| w[1] - w[0] >= X_LABEL_MIN_GAP));
            assert_eq!(selected.last().unwrap().1, "17 ноя");
        }
    }

    #[test]
    fn single_point_is_centered_in_chart_area() {
        // Arrange
        let labels = vec!["25 ноя".to_string()];
        // Act
        let selected = select_x_labels(&labels, 480);
        // Assert
        assert_eq!(
            selected,
            vec![(PADDING_LEFT as f64 + 240.0, "25 ноя".to_string())]
        );
    }

    #[test]
    fn first_x_tick_does_not_cover_y_axis_labels() {
        // Arrange
        let labels: Vec<String> = (0..18).map(|i| format!("{i} ноя")).collect();
        // Act
        // Assert: both chart widths, the first labelled tick clears Y ticks.
        for chart_width in [400, 600] {
            let selected = select_x_labels(&labels, chart_width);
            let first_x = selected.first().unwrap().0;
            assert!(
                first_x - X_LABEL_HALF_WIDTH >= PADDING_LEFT as f64,
                "first X label starts at {first_x}, overlapping the Y ticks"
            );
        }
    }

    #[test]
    fn empty_series_has_no_x_ticks() {
        assert!(select_x_labels(&[], 480).is_empty());
    }

    fn lines_with(values: &[f64]) -> Vec<ChartLine> {
        vec![ChartLine {
            data: values
                .iter()
                .enumerate()
                .map(|(index, value)| (format!("точка {index}"), *value))
                .collect(),
            color: "#000".into(),
            label: "серия".into(),
        }]
    }

    #[test]
    fn display_domain_for_accuracy_range_uses_equal_nice_steps() {
        // Arrange
        let lines = lines_with(&[66.0, 83.0, 100.0]);
        // Act
        let domain = compute_display_domain(&lines, 208);
        // Assert
        assert_eq!(domain.low, 60.0);
        assert_eq!(domain.high, 100.0);
        assert_eq!(domain.ticks, vec![60.0, 70.0, 80.0, 90.0, 100.0]);
    }

    #[test]
    fn display_domain_for_activity_range_uses_nice_step_of_five_hundred() {
        // Arrange
        let lines = lines_with(&[0.0, 622.0, 1900.0]);
        // Act
        let domain = compute_display_domain(&lines, 208);
        // Assert
        assert_eq!(domain.low, 0.0);
        assert_eq!(domain.high, 2000.0);
        assert_eq!(domain.ticks, vec![0.0, 500.0, 1000.0, 1500.0, 2000.0]);
    }

    #[test]
    fn display_domain_flat_series_has_single_tick_at_value() {
        // Arrange
        let lines = lines_with(&[42.0, 42.0, 42.0]);
        // Act
        let domain = compute_display_domain(&lines, 208);
        // Assert: одно деление — исключение из общего правила «деления на каждом шаге».
        assert_eq!(domain.ticks, vec![42.0]);
        assert!(domain.low < 42.0 && domain.high > 42.0);
    }

    #[test]
    fn display_domain_flat_zero_series_uses_unit_step_around_single_tick() {
        // Arrange
        let lines = lines_with(&[0.0, 0.0]);
        // Act
        let domain = compute_display_domain(&lines, 208);
        // Assert: шаг 1 вокруг единственного деления 0 (контракт домена, tester-пин).
        assert_eq!((domain.low, domain.high), (-1.0, 1.0));
        assert_eq!(domain.ticks, vec![0.0]);
    }

    #[test]
    fn display_domain_empty_input_falls_back_without_ticks() {
        // Arrange / Act
        let domain = compute_display_domain(&[], 208);
        // Assert
        assert_eq!((domain.low, domain.high), (0.0, 1.0));
        assert!(domain.ticks.is_empty());
    }

    #[test]
    fn display_domain_max_point_sits_inside_inset_rect() {
        // Arrange
        let lines = lines_with(&[66.0, 100.0]);
        let domain = compute_display_domain(&lines, 208);
        // Act
        let y_max = value_to_y(100.0, &domain, 208, true);
        let y_min = value_to_y(66.0, &domain, 208, true);
        // Assert: строго внутри области осей, с запасом inset от её краёв.
        let inner_top = PADDING_TOP as f64 + domain.inset;
        let inner_bottom = PADDING_TOP as f64 + 208.0 - domain.inset;
        assert!(y_max >= inner_top && y_max < PADDING_TOP as f64 + 208.0);
        assert!(y_max < inner_bottom);
        assert!(y_min > inner_top && y_min <= inner_bottom);
        assert!(
            y_max > PADDING_TOP as f64,
            "точка максимума не на верхней оси"
        );
    }

    #[test]
    fn axis_value_with_percent_suffix_keeps_k_formatting() {
        assert_eq!(format_axis_value_with_suffix(100.0, "%"), "100%");
        assert_eq!(format_axis_value_with_suffix(2500.0, ""), "2.5k");
        assert_eq!(format_axis_value_with_suffix(1500.0, "%"), "1.5k%");
    }
}

