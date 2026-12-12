use leptos::prelude::*;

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

fn compute_global_bounds(lines: &[ChartLine]) -> (f64, f64) {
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

fn format_axis_value(v: f64) -> String {
    if v >= 1000.0 {
        format!("{:.1}k", v / 1000.0)
    } else {
        format!("{:.0}", v)
    }
}

/// Select X-axis ticks: cap the candidates by count, then thin them by gap.
/// The last point always stays; the first is never labelled unless it is the
/// only point, because a centered label at `PADDING_LEFT` covers the Y ticks.
fn select_x_labels(labels: &[String], chart_width: u32) -> Vec<(f64, String)> {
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
}

#[component]
pub fn MultiLineChart(
    #[prop(into)] lines: Signal<Vec<ChartLine>>,
    #[prop(default = 400)] width: u32,
    #[prop(default = 200)] height: u32,
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, into)] test_id: Signal<String>,
    #[prop(optional, into)] empty_text: Signal<String>,
) -> impl IntoView {
    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    let chart_width = width - PADDING_LEFT - PADDING_RIGHT;
    let chart_height = height - PADDING_TOP - PADDING_BOTTOM;

    let y_ticks = move || {
        let (min_val, max_val) = compute_global_bounds(&lines.get());

        if (max_val - min_val).abs() < 0.001 {
            let y = PADDING_TOP as f64 + chart_height as f64 / 2.0;
            return vec![(y, min_val)];
        }

        let tick_count = if chart_height < 100 {
            2
        } else if chart_height < 160 {
            3
        } else {
            4
        };

        (0..=tick_count)
            .map(|i| {
                let ratio = i as f64 / tick_count as f64;
                let y = PADDING_TOP as f64 + chart_height as f64 * (1.0 - ratio);
                let value = min_val + (max_val - min_val) * ratio;
                (y, value)
            })
            .collect::<Vec<_>>()
    };

    let x_label_positions = move || {
        let all_lines = lines.get();
        match all_lines.first() {
            Some(first) => select_x_labels(
                &first
                    .data
                    .iter()
                    .map(|(label, _)| label.clone())
                    .collect::<Vec<_>>(),
                chart_width,
            ),
            None => Vec::new(),
        }
    };

    let polyline_data = move || {
        let all_lines = lines.get();
        let (min_val, max_val) = compute_global_bounds(&all_lines);
        let range = (max_val - min_val).max(1.0);

        all_lines
            .into_iter()
            .enumerate()
            .filter_map(|(line_idx, line)| {
                let count = line.data.len();
                if count == 0 {
                    return None;
                }

                let step_x = if count == 1 {
                    0.0
                } else {
                    chart_width as f64 / (count - 1) as f64
                };

                let points: Vec<(f64, f64)> = line
                    .data
                    .iter()
                    .enumerate()
                    .map(|(i, (_, value))| {
                        let x = if count == 1 {
                            PADDING_LEFT as f64 + chart_width as f64 / 2.0
                        } else {
                            PADDING_LEFT as f64 + i as f64 * step_x
                        };
                        let y = PADDING_TOP as f64 + chart_height as f64
                            - ((value - min_val) / range) * chart_height as f64;
                        (x, y)
                    })
                    .collect();

                let points_str = points
                    .iter()
                    .map(|(x, y)| format!("{:.1},{:.1}", x, y))
                    .collect::<Vec<_>>()
                    .join(" ");

                Some(PolylineData {
                    color: line.color,
                    key: format!("line-{}", line_idx),
                    points_str,
                })
            })
            .collect::<Vec<_>>()
    };

    let circle_data = move || {
        let all_lines = lines.get();
        let (min_val, max_val) = compute_global_bounds(&all_lines);
        let range = (max_val - min_val).max(1.0);

        let mut result = Vec::new();

        for (line_idx, line) in all_lines.into_iter().enumerate() {
            if line.data.len() > 15 || line.data.is_empty() {
                continue;
            }

            let count = line.data.len();
            let step_x = if count == 1 {
                0.0
            } else {
                chart_width as f64 / (count - 1) as f64
            };

            for (i, (_, value)) in line.data.iter().enumerate() {
                let x = if count == 1 {
                    PADDING_LEFT as f64 + chart_width as f64 / 2.0
                } else {
                    PADDING_LEFT as f64 + i as f64 * step_x
                };
                let y = PADDING_TOP as f64 + chart_height as f64
                    - ((value - min_val) / range) * chart_height as f64;

                result.push(CircleData {
                    color: line.color.clone(),
                    x,
                    y,
                    key: (
                        ((line_idx as f64 * 10000.0) + i as f64 * 100.0 + x) as i64,
                        (y * 1000.0) as i64,
                    ),
                });
            }
        }

        result
    };

    let legend_items = move || {
        lines
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, line)| (format!("legend-{}", i), line.color, line.label))
            .collect::<Vec<_>>()
    };

    let class_str = move || format!("{} chart-container w-full", class.get());
    let has_data = move || lines.get().iter().any(|l| !l.data.is_empty());

    view! {
        <div data-testid=test_id_val>
            <Show when=move || !has_data()>
                <div class="flex items-center justify-center" style="width:100%">
                    <svg viewBox=format!("0 0 {} {}", width, height) class=class_str preserveAspectRatio="xMidYMid meet" style="width:100%;height:auto;">
                        <text
                            data-testid="chart-empty-text"
                            x=format!("{}", width / 2)
                            y=format!("{}", height / 2)
                            text-anchor="middle"
                            dominant-baseline="central"
                            fill="var(--fg-muted)"
                            font-size=LABEL_FONT_SIZE
                            font-family="IBM Plex Mono"
                        >
                            {move || empty_text.get()}
                        </text>
                    </svg>
                </div>
            </Show>

            <Show when=move || has_data()>
                <svg viewBox=format!("0 0 {} {}", width, height) class=class_str preserveAspectRatio="xMidYMid meet" style="width:100%;height:auto;">
                    // Y-axis
                    <line
                        x1=PADDING_LEFT
                        y1=PADDING_TOP
                        x2=PADDING_LEFT
                        y2=height - PADDING_BOTTOM
                        stroke="var(--border-light)"
                        stroke-width="1"
                    />
                    // X-axis
                    <line
                        x1=PADDING_LEFT
                        y1=height - PADDING_BOTTOM
                        x2=width - PADDING_RIGHT
                        y2=height - PADDING_BOTTOM
                        stroke="var(--border-light)"
                        stroke-width="1"
                    />

                    // Y-axis labels
                    <For
                        each=move || y_ticks()
                        key=|(_, v)| v.to_bits()
                        children=move |(y, value)| {
                            view! {
                                <text
                                    data-testid="chart-y-label"
                                    x=PADDING_LEFT - 8
                                    y=y
                                    text-anchor="end"
                                    dominant-baseline="central"
                                    fill="var(--fg-muted)"
                                    font-size=LABEL_FONT_SIZE
                                    font-family="IBM Plex Mono"
                                >
                                    {format_axis_value(value)}
                                </text>
                            }
                        }
                    />

                    // X-axis labels
                    <For
                        each=move || x_label_positions()
                        key=|(x, label)| format!("{}-{}", x, label)
                        children=move |(x, label)| {
                            view! {
                                <text
                                    data-testid="chart-x-label"
                                    x=x
                                    y=height - PADDING_BOTTOM + 20
                                    text-anchor="middle"
                                    fill="var(--fg-muted)"
                                    font-size=LABEL_FONT_SIZE
                                    font-family="IBM Plex Mono"
                                >
                                    {label}
                                </text>
                            }
                        }
                    />

                    // Polylines
                    <For
                        each=move || polyline_data()
                        key=|p| p.key.clone()
                        children=move |data| {
                            view! {
                                <polyline
                                    points=data.points_str
                                    fill="none"
                                    stroke=data.color
                                    stroke-width="2"
                                    stroke-linecap="round"
                                    stroke-linejoin="round"
                                />
                            }
                        }
                    />

                    // Data point circles (only when <=15 points)
                    <For
                        each=move || circle_data()
                        key=|c| c.key
                        children=move |data| {
                            view! {
                                <circle
                                    cx=data.x
                                    cy=data.y
                                    r=4
                                    fill=data.color
                                    stroke="var(--bg-paper)"
                                    stroke-width="2"
                                />
                            }
                        }
                    />
                </svg>
            </Show>

            // Legend below SVG
            <div class="flex justify-center gap-2 sm:gap-5 mt-4 flex-wrap">
                <For
                    each=move || legend_items()
                    key=|(key, _, _)| key.clone()
                    children=move |(_, color, label)| {
                        view! {
                            <div class="flex items-center gap-1.5">
                                <span
                                    class="inline-block"
                                    style=format!("width:12px;height:2px;background-color:{}", color)
                                ></span>
                                <span class="font-body text-[11px] sm:text-[12px] uppercase tracking-[0.08em] sm:tracking-[0.1em]" style="color:var(--fg-muted)">
                                    {label}
                                </span>
                            </div>
                        }
                    }
                />
            </div>
        </div>
    }
}
