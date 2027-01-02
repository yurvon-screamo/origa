//! Word presentation slide and its headline sizing rules.

use super::super::word_example_line::WordExampleLine;
use crate::i18n::*;
use crate::ui_components::{FuriganaText, WordTranslations};
use leptos::prelude::*;
use origa::domain::NativeLanguage;
use std::collections::HashSet;

/// Headline size for a presented word (uwuwu#3104, tester fail): a long
/// single-token word such as 朝鮮民主主義人民共和国 at text-5xl is wider
/// than the card on a phone width and its ruby cannot wrap
/// (`.furigana-ruby` nowrap, #2564), so it ran past the card edge. On
/// narrow screens the size steps down with word length so the whole word
/// fits; on wider screens the display size stays, where long words wrap
/// between tokens instead (the lesson BDD pins that wrap from 640px up).
fn word_headline_size(word: &str) -> &'static str {
    match word.chars().count() {
        0..=5 => "text-5xl",
        6..=7 => "text-5xl max-sm:text-4xl",
        8..=10 => "text-5xl max-sm:text-3xl",
        11..=14 => "text-5xl max-sm:text-2xl",
        _ => "text-5xl max-sm:text-xl",
    }
}

/// Class line of a presented word headline: serif, the length-based size
/// and the shared word-presentation rules.
pub(in super::super) fn word_headline_class(word: &str) -> String {
    format!(
        "font-serif {} text-[var(--fg-black)] word-presentation",
        word_headline_size(word)
    )
}

#[component]
pub(super) fn WordSlide(
    word: String,
    translations: Vec<String>,
    known_kanji: RwSignal<HashSet<char>>,
    native_language: NativeLanguage,
) -> impl IntoView {
    let word_stored = StoredValue::new(word.clone());
    let translations_stored = StoredValue::new(translations.clone());
    let i18n = use_i18n();

    view! {
        <div class="text-center space-y-4" data-testid="acquaintance-word-slide">
            <p class=format!("{} leading-tight", word_headline_class(&word))>
                <FuriganaText
                    text=word_stored.get_value()
                    known_kanji=known_kanji.get_untracked()
                    native_language=native_language
                    with_kanji_tooltip=true
                />
            </p>
            <div class="pt-2">
                <Show
                    when=move || !translations_stored.get_value().is_empty()
                    fallback=move || {
                        view! {
                            <p
                                class="font-body text-sm text-[var(--fg-black)]"
                                data-testid="acquaintance-no-translation"
                            >
                                {t!(i18n, common.no_translation)}
                            </p>
                        }
                    }
                >
                    <WordTranslations
                        translations=Signal::derive(move || translations_stored.get_value())
                        test_id=Signal::derive(|| "acquaintance-translations".to_string())
                    />
                </Show>
            </div>
            <WordExampleLine
                word=word_stored.get_value()
                prominent=true
                known_kanji=known_kanji.get_untracked()
                native_language=native_language
            />
        </div>
    }
}

#[cfg(test)]
mod word_headline_size_tests {
    use super::{word_headline_class, word_headline_size};

    #[test]
    fn short_words_keep_the_display_size_everywhere() {
        assert_eq!(word_headline_size("猫"), "text-5xl");
        assert_eq!(word_headline_size("毎朝"), "text-5xl");
    }

    #[test]
    fn long_words_step_down_only_on_narrow_screens() {
        // 朝鮮民主主義人民共和国 — the word from the tester fail frame.
        assert_eq!(
            word_headline_size("朝鮮民主主義人民共和国"),
            "text-5xl max-sm:text-2xl"
        );
        assert_eq!(
            word_headline_size("あいうえおか"),
            "text-5xl max-sm:text-4xl"
        );
        assert_eq!(
            word_headline_size("あいうえおかきくけこ"),
            "text-5xl max-sm:text-3xl"
        );
        assert_eq!(
            word_headline_size("あいうえおかきくけこさしすせそ"),
            "text-5xl max-sm:text-xl"
        );
    }

    #[test]
    fn headline_class_carries_the_size_and_the_shared_rules() {
        let class = word_headline_class("国際オリンピック委員会");
        assert_eq!(
            class,
            "font-serif text-5xl max-sm:text-2xl text-[var(--fg-black)] word-presentation"
        );
    }
}
