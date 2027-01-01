//! Part of `multi_line_chart.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

#[component]
pub fn MultiLineChart(
    #[prop(into)] lines: Signal<Vec<ChartLine>>,
    #[prop(default = 400)] width: u32,
    #[prop(default = 200)] height: u32,
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, into)] test_id: Signal<String>,
    #[prop(optional, into)] empty_text: Signal<String>,
    #[prop(optional, into)] value_suffix: Signal<String>,
) -> impl IntoView {
    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    let chart_width = width - PADDING_LEFT - PADDING_RIGHT;
    let chart_height = height - PADDING_TOP - PADDING_BOTTOM;

    let y_ticks = move || {
        let domain = compute_display_domain(&lines.get(), chart_height);
        domain
            .ticks
            .iter()
            .map(|value| (value_to_y(*value, &domain, chart_height, false), *value))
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
        let domain = compute_display_domain(&all_lines, chart_height);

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
                        let y = value_to_y(*value, &domain, chart_height, true);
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
        let domain = compute_display_domain(&all_lines, chart_height);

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
                let y = value_to_y(*value, &domain, chart_height, true);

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
                            let suffix = value_suffix.get();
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
                                    {format_axis_value_with_suffix(value, &suffix)}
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

            // Legend below SVG — only when more than one line needs
            // disambiguation (single-line charts label themselves in
            // the card title; uwuwu#2648).
            <Show when={move || lines.get().len() > 1}>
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
            </Show>
        </div>
    }
}
