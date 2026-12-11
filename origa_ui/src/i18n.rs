use leptos_i18n::context::CookieOptions;
use leptos_use::SameSite;
use origa::domain::NativeLanguage;

#[allow(
    clippy::module_inception,
    clippy::incompatible_msrv,
    unused_imports,
    dead_code
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/i18n/mod.rs"));
}

pub use generated::i18n::{I18nContextProvider, Locale, use_i18n};
pub use leptos_i18n::{I18nContext, t, t_string, td_string};

const LOCALE_COOKIE_MAX_AGE_MS: i64 = 365 * 24 * 60 * 60 * 1000;

pub fn persistent_locale_cookie_options() -> CookieOptions<Locale> {
    CookieOptions::default()
        .max_age::<i64>(Some(LOCALE_COOKIE_MAX_AGE_MS))
        .same_site::<SameSite>(Some(SameSite::Lax))
}

pub fn native_language_to_locale(lang: &NativeLanguage) -> Locale {
    match lang {
        NativeLanguage::English => Locale::en,
        NativeLanguage::Russian => Locale::ru,
        NativeLanguage::Korean => Locale::ko,
        NativeLanguage::Vietnamese => Locale::vi,
    }
}

pub fn locale_to_native_language(locale: &Locale) -> NativeLanguage {
    match locale {
        Locale::en => NativeLanguage::English,
        Locale::ru => NativeLanguage::Russian,
        Locale::ko => NativeLanguage::Korean,
        Locale::vi => NativeLanguage::Vietnamese,
    }
}

/// Stable locale code for telemetry event properties (ADR-054 §5):
/// `"en"` | `"ru"` | `"ko"` | `"vi"`.
pub fn locale_code(locale: &Locale) -> &'static str {
    match locale {
        Locale::en => "en",
        Locale::ru => "ru",
        Locale::ko => "ko",
        Locale::vi => "vi",
    }
}

/// Pick the counted-noun form for `count` and substitute `{count}`.
///
/// `forms` is `[one, few, many]`: Russian uses all three (1 / 2–4 / 5+,
/// with the 11–14 exception), English only distinguishes 1, and Korean /
/// Vietnamese have no plural inflection, so their translators repeat one
/// template in all three slots.
pub fn counted_phrase(locale: Locale, count: usize, forms: [&str; 3]) -> String {
    let template = match locale {
        Locale::ru => {
            if count % 10 == 1 && count % 100 != 11 {
                forms[0]
            } else if (2..=4).contains(&(count % 10)) && !(12..=14).contains(&(count % 100)) {
                forms[1]
            } else {
                forms[2]
            }
        },
        Locale::en => {
            if count == 1 {
                forms[0]
            } else {
                forms[2]
            }
        },
        Locale::ko | Locale::vi => forms[2],
    };
    template.replace("{count}", &count.to_string())
}

/// «N слово / слова / слов» in the current locale (0 uses the many-form,
/// which reads «0 слов» / «0 words» in every shipped locale).
pub fn format_word_count(i18n: I18nContext<Locale>, count: usize) -> String {
    let summary = i18n.get_keys_untracked().onboarding().summary();
    let single = summary.word_single().inner().to_string();
    let dual = summary.word_dual().inner().to_string();
    let plural = summary.word_plural().inner().to_string();
    counted_phrase(
        i18n.get_locale_untracked(),
        count,
        [&single, &dual, &plural],
    )
}

/// «N набор / набора / наборов» in the current locale.
pub fn format_set_count(i18n: I18nContext<Locale>, count: usize) -> String {
    let summary = i18n.get_keys_untracked().onboarding().summary();
    let single = summary.set_single().inner().to_string();
    let dual = summary.set_dual().inner().to_string();
    let plural = summary.set_plural().inner().to_string();
    counted_phrase(
        i18n.get_locale_untracked(),
        count,
        [&single, &dual, &plural],
    )
}

/// «N новое / новых» — the adjectival counter for freshly found words.
pub fn format_new_count(i18n: I18nContext<Locale>, count: usize) -> String {
    let summary = i18n.get_keys_untracked().onboarding().summary();
    let single = summary.new_single().inner().to_string();
    let dual = summary.new_dual().inner().to_string();
    let plural = summary.new_plural().inner().to_string();
    counted_phrase(
        i18n.get_locale_untracked(),
        count,
        [&single, &dual, &plural],
    )
}

#[cfg(test)]
mod counted_phrase_tests {
    use super::*;

    const RU_WORD: [&str; 3] = ["{count} слово", "{count} слова", "{count} слов"];
    const RU_SET: [&str; 3] = ["{count} набор", "{count} набора", "{count} наборов"];

    #[test]
    fn russian_word_forms_follow_the_declension_table() {
        let cases = [
            (1, "1 слово"),
            (2, "2 слова"),
            (3, "3 слова"),
            (4, "4 слова"),
            (5, "5 слов"),
            (11, "11 слов"),
            (12, "12 слов"),
            (14, "14 слов"),
            (21, "21 слово"),
            (22, "22 слова"),
            (25, "25 слов"),
            (101, "101 слово"),
            (111, "111 слов"),
            (112, "112 слов"),
            (121, "121 слово"),
            (122, "122 слова"),
            (664, "664 слова"),
        ];
        for (count, expected) in cases {
            assert_eq!(
                counted_phrase(Locale::ru, count, RU_WORD),
                expected,
                "count={count}"
            );
        }
    }

    #[test]
    fn russian_set_forms_follow_the_declension_table() {
        assert_eq!(counted_phrase(Locale::ru, 1, RU_SET), "1 набор");
        assert_eq!(counted_phrase(Locale::ru, 2, RU_SET), "2 набора");
        assert_eq!(counted_phrase(Locale::ru, 5, RU_SET), "5 наборов");
        assert_eq!(counted_phrase(Locale::ru, 21, RU_SET), "21 набор");
    }

    #[test]
    fn english_uses_singular_only_for_one() {
        let forms = ["{count} word", "{count} words", "{count} words"];
        assert_eq!(counted_phrase(Locale::en, 1, forms), "1 word");
        assert_eq!(counted_phrase(Locale::en, 0, forms), "0 words");
        assert_eq!(counted_phrase(Locale::en, 21, forms), "21 words");
    }

    #[test]
    fn korean_and_vietnamese_use_the_single_form_for_every_count() {
        let ko = ["단어 {count}개", "단어 {count}개", "단어 {count}개"];
        assert_eq!(counted_phrase(Locale::ko, 1, ko), "단어 1개");
        assert_eq!(counted_phrase(Locale::ko, 5, ko), "단어 5개");
        let vi = ["{count} từ", "{count} từ", "{count} từ"];
        assert_eq!(counted_phrase(Locale::vi, 1, vi), "1 từ");
        assert_eq!(counted_phrase(Locale::vi, 21, vi), "21 từ");
    }
}
