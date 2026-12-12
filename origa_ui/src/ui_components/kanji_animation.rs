use crate::i18n::{t, t_string, use_i18n};
use crate::loaders::kanji_bundle_store::KanjiBundleType;
use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum KanjiViewMode {
    #[default]
    Animation,
    Frames,
}

fn add_animation_delays(svg_html: &str, stroke_time: f32) -> (String, usize) {
    let mut result = String::with_capacity(svg_html.len() + 1000);
    let mut stroke_index = 0usize;
    let mut pos = 0;

    while let Some(rel_start) = svg_html[pos..].find("<path") {
        let abs_start = pos + rel_start;
        result.push_str(&svg_html[pos..abs_start]);

        let rest = &svg_html[abs_start..];
        let Some(tag_end) = rest.find('>') else {
            break;
        };
        let path_tag = &rest[..=tag_end];

        if path_tag.contains("class=\"bg\"") || path_tag.contains("class='bg'") {
            result.push_str(path_tag);
        } else {
            let delay = stroke_index as f32 * stroke_time;
            let style_attr = format!(" style=\"animation-delay:{:.3}s\"", delay);
            let insert_pos = if path_tag.ends_with("/>") {
                path_tag.len() - 2
            } else {
                path_tag.len() - 1
            };
            result.push_str(&path_tag[..insert_pos]);
            result.push_str(&style_attr);
            result.push_str(&path_tag[insert_pos..]);
            stroke_index += 1;
        }

        pos = abs_start + tag_end + 1;
    }
    result.push_str(&svg_html[pos..]);
    (result, stroke_index)
}

#[component]
pub fn KanjiAnimation(
    kanji: String,
    #[prop(optional)] mode: KanjiViewMode,
    #[prop(optional, into)] test_id: Signal<String>,
    #[prop(into)] fallback: Option<String>,
) -> impl IntoView {
    let i18n = use_i18n();
    // uwuwu#2250: the error branch always carries text — an explicit
    // `Some` wins, otherwise the localized unavailable-animation
    // label is the component default, so `fallback=None` callers
    // never render an empty container. Derived (not computed once at
    // mount) so a locale switch without remount re-renders the label
    // in the new language — the Suspense fallback beside it is
    // reactive the same way.
    let fallback_text = {
        let explicit = fallback.clone();
        Signal::derive(move || {
            explicit
                .clone()
                .or_else(|| Some(t_string!(i18n, kanji_page.animation_unavailable).to_string()))
        })
    };

    let encoded = urlencoding::encode(&kanji);
    let svg_path = match mode {
        KanjiViewMode::Animation => {
            format!("kanji_animations/{}.svg", encoded)
        },
        KanjiViewMode::Frames => format!("kanji_frames/{}.svg", encoded),
    };

    let container_class = match mode {
        KanjiViewMode::Animation => "kanji-animation-container kanji-animation-svg",
        KanjiViewMode::Frames => "kanji-animation-container kanji-frames-svg",
    };

    let svg_content = LocalResource::new(move || {
        let path = svg_path.clone();
        let kanji_str = kanji.clone();
        let mode_val = mode;

        async move {
            let bundle_type = match mode_val {
                KanjiViewMode::Animation => KanjiBundleType::Animations,
                KanjiViewMode::Frames => KanjiBundleType::Frames,
            };
            // Bundles → manifest gates → CDN fallback (#540), all in the
            // shared art-fetch helper.
            crate::loaders::kanji_art_manifest::fetch_kanji_art_svg(bundle_type, &kanji_str, &path)
                .await
        }
    });

    // uwuwu#2250: no hide-on-pause cycle. The stroke CSS animation
    // plays once on mount (per-path delays) and the completed diagram
    // stays mounted — an empty 109x109 slot during a pause phase was
    // the “missing diagram” symptom.
    let stroke_time = 0.4f32;

    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    view! {
        <div data-testid=test_id_val class={container_class}>
            <Suspense fallback=move || view! { <div class="kanji-loading">{t!(i18n, ui.loading_animation)}</div> }>
                {move || {
                    let svg_content_state = svg_content.get();
                    let is_error = svg_content_state == Some(None);
                    let svg_result = svg_content_state.flatten();

                    if is_error {
                        let fallback_value = fallback_text.get();
                        fallback_value.as_ref().map(|text| {
                            view! {
                                <div class="kanji-fallback">{text.to_string()}</div>
                            }
                            .into_any()
                        })
                    } else {
                        svg_result.map(move |svg_html: String| {
                            let (modified_svg, _strokes) = add_animation_delays(&svg_html, stroke_time);
                            view! {
                                <div inner_html={modified_svg} />
                            }
                            .into_any()
                        })
                    }
                }}
            </Suspense>
        </div>
    }
}

#[component]
pub fn KanjiWritingSection(
    kanji: String,
    #[prop(optional)] mode: KanjiViewMode,
    #[prop(optional, into)] test_id: Signal<String>,
    #[prop(optional)] fallback: Option<String>,
) -> impl IntoView {
    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    view! {
        <div data-testid=test_id_val class="kanji-writing-section">
            <div class="kanji-writing-grid">
                <KanjiAnimation
                    kanji={kanji.clone()}
                    mode={mode}
                    test_id="kanji-animation"
                    fallback={fallback.clone()}
                />
            </div>
        </div>
    }
}
