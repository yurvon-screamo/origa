use leptos::prelude::*;
use origa::dictionary::kanji::get_kanji_info;
use origa::domain::{JapaneseChar, NativeLanguage};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum SegmentCharKind {
    Kanji,
    Other,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct SegmentChar {
    pub(crate) ch: char,
    pub(crate) kind: SegmentCharKind,
}

pub(crate) fn split_segment_to_chars(text: &str) -> Vec<SegmentChar> {
    text.chars()
        .map(|ch| {
            let kind = if ch.is_kanji() {
                SegmentCharKind::Kanji
            } else {
                SegmentCharKind::Other
            };
            SegmentChar { ch, kind }
        })
        .collect()
}

fn segment_has_kanji(text: &str) -> bool {
    text.chars().any(|c| c.is_kanji())
}

/// Adaptive `rt` size class (uwuwu#2258): target size =
/// clamp(base glyphs / reading kana, 0.45em, 0.6em), quantized DOWN to the
/// CSS bucket classes `.furigana-rt-60/-55/-50/-45` in `input.css`, each
/// carrying its own `max(<step>em, 9px)` readability floor (the renderer
/// does not know px). Quantizing down keeps the average pitch of the base
/// glyphs inside the 1.25em norm (see the task body, H3 table): a long
/// reading over few kanji shrinks instead of stretching the word apart.
/// One bucket table for every UI renderer — plain, hover, example and
/// token paths all call this.
pub(crate) fn furigana_rt_class(text: &str, reading: &str) -> String {
    let base_glyphs = text.chars().count();
    let reading_kana = reading.chars().count();
    if base_glyphs == 0 || reading_kana == 0 {
        return "furigana-rt".to_string();
    }
    let target = (base_glyphs as f64 / reading_kana as f64).clamp(0.45, 0.6);
    let bucket = [60, 55, 50, 45]
        .into_iter()
        .find(|step| target * 100.0 >= *step as f64 - 1e-9)
        .unwrap_or(45);
    format!("furigana-rt furigana-rt-{bucket}")
}

pub(crate) fn render_segment_with_hover(
    text: String,
    reading: Option<String>,
    is_known: bool,
    native_language: Option<NativeLanguage>,
    segment_id: usize,
    hovered: RwSignal<Option<(usize, usize)>>,
) -> AnyView {
    let Some(lang) = native_language else {
        return render_plain_segment(text, reading, is_known).into_any();
    };
    if !segment_has_kanji(&text) {
        return render_plain_segment(text, reading, is_known).into_any();
    }

    let chars = split_segment_to_chars(&text);
    let char_descs: Vec<Option<String>> = chars
        .iter()
        .map(|sc| {
            if sc.kind == SegmentCharKind::Kanji {
                get_kanji_info(&sc.ch.to_string())
                    .ok()
                    .map(|info| info.description(&lang))
            } else {
                None
            }
        })
        .collect();

    let has_any_tooltip = char_descs.iter().any(|d| d.is_some());
    if !has_any_tooltip {
        return render_plain_segment(text, reading, is_known).into_any();
    }

    let rt_class = reading
        .as_deref()
        .map(|r| furigana_rt_class(&text, r))
        .unwrap_or_else(|| "furigana-rt".to_string());
    let reading_view = reading.map(|r| {
        let rt_class = rt_class.clone();
        view! {
            <rp>"("</rp>
            <rt class=rt_class>{r}</rt>
            <rp>")"</rp>
        }
        .into_any()
    });

    let class = if is_known {
        "furigana-hidden furigana-ruby anima-furigana-show"
    } else {
        "furigana-ruby anima-furigana-show"
    };

    let char_descs_stored = StoredValue::new(char_descs);
    let chars_stored = StoredValue::new(chars);

    view! {
        <ruby class=class>
            <For
                each=move || {
                    chars_stored
                        .get_value()
                        .iter()
                        .copied()
                        .enumerate()
                        .collect::<Vec<_>>()
                }
                key=|(idx, sc): &(usize, SegmentChar)| (*idx, sc.ch)
                let:pair
            >
                {move || {
                    let (char_idx, sc) = pair;
                    let desc = char_descs_stored.get_value()[char_idx].clone();
                    let ch = sc.ch;
                    let key = (segment_id, char_idx);
                    let is_active = move || hovered.get() == Some(key);
                    let enter = move |_| hovered.set(Some(key));
                    let leave = move |_| {
                        if hovered.get() == Some(key) {
                            hovered.set(None);
                        }
                    };
                    let click = move |ev: leptos::ev::MouseEvent| {
                        ev.stop_propagation();
                        hovered.update(|h| {
                            *h = if *h == Some(key) { None } else { Some(key) };
                        });
                    };
                    let desc_text = desc.clone().unwrap_or_default();
                    let has_desc = desc.is_some();
                    view! {
                        <span
                            class=move || {
                                if sc.kind == SegmentCharKind::Kanji && is_active() {
                                    "kanji-char-hover kanji-hover-active"
                                } else if sc.kind == SegmentCharKind::Kanji {
                                    "kanji-char-hover"
                                } else {
                                    ""
                                }
                            }
                            on:mouseenter=enter
                            on:mouseleave=leave
                            on:click=click
                        >
                            {ch}
                            <Show when=move || sc.kind == SegmentCharKind::Kanji && has_desc && is_active()>
                                <div class="kanji-popup" on:click=move |ev: leptos::ev::MouseEvent| ev.stop_propagation()>
                                    <div class="kanji-popup-char font-serif">{ch}</div>
                                    <div class="kanji-popup-desc">{desc_text.clone()}</div>
                                </div>
                            </Show>
                        </span>
                    }
                }}
            </For>
            {reading_view}
        </ruby>
    }
    .into_any()
}

pub(crate) fn render_plain_segment(
    text: String,
    reading: Option<String>,
    is_known: bool,
) -> impl IntoView {
    match reading {
        Some(reading) => {
            let class = if is_known {
                "furigana-hidden furigana-ruby anima-furigana-show"
            } else {
                "furigana-ruby anima-furigana-show"
            };
            let rt_class = furigana_rt_class(&text, &reading);
            view! {
                <ruby class=class>
                    {text}
                    <rp>"("</rp>
                    <rt class=rt_class>{reading}</rt>
                    <rp>")"</rp>
                </ruby>
            }
            .into_any()
        },
        None => view! {
            <span class="furigana-plain">{text}</span>
        }
        .into_any(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_multi_kanji_segment_into_kanji_chars() {
        let chars = split_segment_to_chars("木綿");
        assert_eq!(chars.len(), 2);
        assert_eq!(chars[0].ch, '木');
        assert_eq!(chars[0].kind, SegmentCharKind::Kanji);
        assert_eq!(chars[1].ch, '綿');
        assert_eq!(chars[1].kind, SegmentCharKind::Kanji);
    }

    #[test]
    fn splits_hiragana_segment_as_all_other() {
        let chars = split_segment_to_chars("こちら");
        assert_eq!(chars.len(), 3);
        for sc in &chars {
            assert_eq!(sc.kind, SegmentCharKind::Other);
        }
        assert_eq!(chars[0].ch, 'こ');
        assert_eq!(chars[1].ch, 'ち');
        assert_eq!(chars[2].ch, 'ら');
    }

    #[test]
    fn splits_mixed_kanji_kana_segment_correctly() {
        let chars = split_segment_to_chars("お木");
        assert_eq!(chars.len(), 2);
        assert_eq!(chars[0].ch, 'お');
        assert_eq!(chars[0].kind, SegmentCharKind::Other);
        assert_eq!(chars[1].ch, '木');
        assert_eq!(chars[1].kind, SegmentCharKind::Kanji);
    }

    #[test]
    fn splits_empty_segment_to_empty_vec() {
        let chars = split_segment_to_chars("");
        assert!(chars.is_empty());
    }

    #[test]
    fn splits_latin_chars_as_other() {
        let chars = split_segment_to_chars("abc");
        assert_eq!(chars.len(), 3);
        for sc in &chars {
            assert_eq!(sc.kind, SegmentCharKind::Other);
        }
    }

    // uwuwu#2258 bucket table (H3): target = clamp(glyphs/kana, .45, .6)
    // quantized down. 駐車場 segments 1 glyph over 3/2/3 kana.
    #[test]
    fn rt_class_quantizes_ratio_down_to_buckets() {
        // 2 glyphs / 4 kana = 0.50 -> 50 (建物 at the 0.5em step, pitch 1.0)
        assert_eq!(
            furigana_rt_class("建物", "タテモノ"),
            "furigana-rt furigana-rt-50"
        );
        // 1 glyph / 3 kana = 0.33 -> clamped 0.45 floor step
        assert_eq!(
            furigana_rt_class("駐", "チュウ"),
            "furigana-rt furigana-rt-45"
        );
        // 1 glyph / 2 kana = 0.50 -> 50
        assert_eq!(
            furigana_rt_class("車", "シャ"),
            "furigana-rt furigana-rt-50"
        );
        // 1 glyph / 2 kana = 0.50 -> 50
        assert_eq!(
            furigana_rt_class("猫", "ネコ"),
            "furigana-rt furigana-rt-50"
        );
        // 3 glyphs / 5 kana = 0.60 -> 60 (委員会 merged already fits)
        assert_eq!(
            furigana_rt_class("委員会", "イインカイ"),
            "furigana-rt furigana-rt-60"
        );
        // 2 glyphs / 3 kana = 0.666 -> clamp 0.60
        assert_eq!(
            furigana_rt_class("食べ", "たべ"),
            "furigana-rt furigana-rt-60"
        );
        // 5 glyphs / 9 kana = 0.555 -> quantize down to 55
        assert_eq!(
            furigana_rt_class("あいうえお", "アイウエオカキクケ"),
            "furigana-rt furigana-rt-55"
        );
    }

    // uwuwu#2258 tester boundary pins: quantization goes DOWN to the
    // step at or below the target — ratios just under a step must not
    // round up, or the average pitch leaves the 1.25em norm.
    #[test]
    fn rt_class_quantizes_down_just_below_each_step() {
        // 6 glyphs / 11 kana = 0.545 -> 50, not the nearer 55.
        assert_eq!(
            furigana_rt_class(&"あ".repeat(6), &"ア".repeat(11)),
            "furigana-rt furigana-rt-50"
        );
        // 7 glyphs / 12 kana = 0.583 -> 55, not the nearer 60.
        assert_eq!(
            furigana_rt_class(&"あ".repeat(7), &"ア".repeat(12)),
            "furigana-rt furigana-rt-55"
        );
        // 12 glyphs / 25 kana = 0.48 -> 45, not the nearer 50.
        assert_eq!(
            furigana_rt_class(&"あ".repeat(12), &"ア".repeat(25)),
            "furigana-rt furigana-rt-45"
        );
        // 4 glyphs / 9 kana = 0.444 -> below the 0.45 clamp floor -> 45.
        assert_eq!(
            furigana_rt_class(&"あ".repeat(4), &"ア".repeat(9)),
            "furigana-rt furigana-rt-45"
        );
        // Exact step ratio stays on the step: 11 glyphs / 20 kana = 0.55.
        assert_eq!(
            furigana_rt_class(&"あ".repeat(11), &"ア".repeat(20)),
            "furigana-rt furigana-rt-55"
        );
    }

    #[test]
    fn rt_class_falls_back_without_reading_or_base() {
        assert_eq!(furigana_rt_class("猫", ""), "furigana-rt");
        assert_eq!(furigana_rt_class("", "ネコ"), "furigana-rt");
    }

    #[test]
    fn splits_single_kanji_segment() {
        let chars = split_segment_to_chars("猫");
        assert_eq!(chars.len(), 1);
        assert_eq!(chars[0].ch, '猫');
        assert_eq!(chars[0].kind, SegmentCharKind::Kanji);
    }
}
