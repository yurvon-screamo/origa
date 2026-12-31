use leptos_i18n::context::CookieOptions;
use leptos_use::SameSite;
use origa::domain::NativeLanguage;

#[allow(
    clippy::module_inception,
    clippy::incompatible_msrv,
    unused_imports,
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used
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
    let counters = i18n.get_keys_untracked().common().counters();
    let single = counters.word_one().inner().to_string();
    let dual = counters.word_few().inner().to_string();
    let plural = counters.word_many().inner().to_string();
    counted_phrase(
        i18n.get_locale_untracked(),
        count,
        [&single, &dual, &plural],
    )
}

/// «N набор / набора / наборов» in the current locale.
pub fn format_set_count(i18n: I18nContext<Locale>, count: usize) -> String {
    let counters = i18n.get_keys_untracked().common().counters();
    let single = counters.set_one().inner().to_string();
    let dual = counters.set_few().inner().to_string();
    let plural = counters.set_many().inner().to_string();
    counted_phrase(
        i18n.get_locale_untracked(),
        count,
        [&single, &dual, &plural],
    )
}

/// «N новое / новых» — the adjectival counter for freshly found words.
pub fn format_new_count(i18n: I18nContext<Locale>, count: usize) -> String {
    let counters = i18n.get_keys_untracked().common().counters();
    let single = counters.new_one().inner().to_string();
    let dual = counters.new_few().inner().to_string();
    let plural = counters.new_many().inner().to_string();
    counted_phrase(
        i18n.get_locale_untracked(),
        count,
        [&single, &dual, &plural],
    )
}

/// «N карточку / карточки / карточек» (accusative) — the object of an
/// impersonal participle («Найдено …», «Создано …») or of «Вы знаете …».
pub fn format_card_count_acc(i18n: I18nContext<Locale>, count: usize) -> String {
    let counters = i18n.get_keys_untracked().common().counters();
    let single = counters.card_acc_one().inner().to_string();
    let dual = counters.card_acc_few().inner().to_string();
    let plural = counters.card_acc_many().inner().to_string();
    counted_phrase(
        i18n.get_locale_untracked(),
        count,
        [&single, &dual, &plural],
    )
}

/// «N карточки / карточек» (genitive) — after «из» in «Вы знаете N из M».
pub fn format_card_count_gen(i18n: I18nContext<Locale>, count: usize) -> String {
    let counters = i18n.get_keys_untracked().common().counters();
    let single = counters.card_gen_one().inner().to_string();
    let dual = counters.card_gen_few().inner().to_string();
    let plural = counters.card_gen_many().inner().to_string();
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
    // uwuwu#2458: «карточка» accusative (after «Найдено/Создано/Вы знаете»)
    // and genitive (after «из») triples.
    const RU_CARD_ACC: [&str; 3] = ["{count} карточку", "{count} карточки", "{count} карточек"];
    const RU_CARD_GEN: [&str; 3] = ["{count} карточки", "{count} карточек", "{count} карточек"];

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
    fn russian_card_accusative_forms_follow_the_declension_table() {
        let cases = [
            (1, "1 карточку"),
            (2, "2 карточки"),
            (3, "3 карточки"),
            (5, "5 карточек"),
            (11, "11 карточек"),
            (12, "12 карточек"),
            (21, "21 карточку"),
            (22, "22 карточки"),
            (101, "101 карточку"),
        ];
        for (count, expected) in cases {
            assert_eq!(
                counted_phrase(Locale::ru, count, RU_CARD_ACC),
                expected,
                "count={count}"
            );
        }
    }

    #[test]
    fn russian_card_genitive_forms_follow_the_declension_table() {
        let cases = [
            (1, "1 карточки"),
            (2, "2 карточек"),
            (5, "5 карточек"),
            (11, "11 карточек"),
            (21, "21 карточки"),
            (101, "101 карточки"),
        ];
        for (count, expected) in cases {
            assert_eq!(
                counted_phrase(Locale::ru, count, RU_CARD_GEN),
                expected,
                "count={count}"
            );
        }
    }

    fn locale_leaf(raw: &str, path: &[&str]) -> String {
        let value: serde_json::Value = serde_json::from_str(raw).expect("locale JSON parses");
        let mut node = &value;
        for key in path {
            node = node
                .get(*key)
                .unwrap_or_else(|| panic!("missing {}", path.join(".")));
        }
        node.as_str()
            .unwrap_or_else(|| panic!("{} is not a string", path.join(".")))
            .to_string()
    }

    /// uwuwu#2458 cold path: the shipped JSON, not test constants, carries
    /// the card triples and the six counted surfaces with named placeholders.
    #[test]
    fn shipped_locales_pin_card_counters_and_counted_surfaces() {
        type Pin = (&'static [&'static str], &'static str);
        type LocalePins = (&'static str, &'static str, &'static [Pin]);
        let cases: &[LocalePins] = &[
            (
                "ru",
                include_str!("../locales/ru.json"),
                &[
                    (&["common", "counters", "card_acc_one"], "{count} карточку"),
                    (&["common", "counters", "card_acc_few"], "{count} карточки"),
                    (&["common", "counters", "card_acc_many"], "{count} карточек"),
                    (&["common", "counters", "card_gen_one"], "{count} карточки"),
                    (&["common", "counters", "card_gen_few"], "{count} карточек"),
                    (&["common", "counters", "card_gen_many"], "{count} карточек"),
                    (
                        &["onboarding", "scoring", "you_know_count"],
                        "Вы знаете {known_cards} из {total_cards}",
                    ),
                    (&["words", "anki_import", "found_cards"], "Найдено {cards}"),
                    (
                        &["words", "anki_import", "imported_cards"],
                        "Импортировано {cards}",
                    ),
                    (&["sets", "import_success"], "Успешно создано {cards}"),
                    (
                        &["sets", "import_partial"],
                        "Создано {cards}, пропущено {skipped} (уже есть)",
                    ),
                    (
                        &["sets", "import_with_errors"],
                        "Создано {cards}, пропущено {skipped}, ошибок: {errors}",
                    ),
                ],
            ),
            (
                "en",
                include_str!("../locales/en.json"),
                &[
                    (&["common", "counters", "card_acc_one"], "{count} card"),
                    (&["common", "counters", "card_acc_few"], "{count} cards"),
                    (&["common", "counters", "card_acc_many"], "{count} cards"),
                    (&["common", "counters", "card_gen_one"], "{count} card"),
                    (&["common", "counters", "card_gen_few"], "{count} cards"),
                    (&["common", "counters", "card_gen_many"], "{count} cards"),
                    (
                        &["onboarding", "scoring", "you_know_count"],
                        "You know {known_cards} of {total_cards}",
                    ),
                    (&["words", "anki_import", "found_cards"], "Found {cards}"),
                    (
                        &["words", "anki_import", "imported_cards"],
                        "Imported {cards}",
                    ),
                    (&["sets", "import_success"], "Successfully created {cards}"),
                    (
                        &["sets", "import_partial"],
                        "Created {cards}, skipped {skipped} (already present)",
                    ),
                    (
                        &["sets", "import_with_errors"],
                        "Created {cards}, skipped {skipped}, errors: {errors}",
                    ),
                ],
            ),
        ];
        for (locale, raw, pins) in cases {
            for (path, expected) in *pins {
                let actual = locale_leaf(raw, path);
                assert_eq!(&actual, *expected, "{locale}: {}", path.join("."));
                assert!(
                    !actual.contains("{}"),
                    "{locale}: {} must not keep a positional placeholder",
                    path.join(".")
                );
            }
        }
    }

    #[test]
    fn english_uses_singular_only_for_one() {
        let forms = ["{count} word", "{count} words", "{count} words"];
        assert_eq!(counted_phrase(Locale::en, 1, forms), "1 word");
        assert_eq!(counted_phrase(Locale::en, 0, forms), "0 words");
        assert_eq!(counted_phrase(Locale::en, 21, forms), "21 words");
    }

    // uwuwu#2458 (tester): developer pins check constants against
    // counted_phrase and ru/en JSON leaves separately; these pins compose
    // the shipped JSON triples through counted_phrase into the full
    // surface strings, so a wrong triple, a swapped template slot, or a
    // reintroduced positional "{}" in any locale fails here. ko/vi shipped
    // templates were not pinned by the developer suite (ru/en only).
    fn shipped_card_triple(raw: &str, one: &str, few: &str, many: &str) -> [String; 3] {
        [
            locale_leaf(raw, &["common", "counters", one]),
            locale_leaf(raw, &["common", "counters", few]),
            locale_leaf(raw, &["common", "counters", many]),
        ]
    }

    fn counted_from(locale: Locale, count: usize, forms: &[String; 3]) -> String {
        counted_phrase(locale, count, [&forms[0], &forms[1], &forms[2]])
    }

    #[test]
    fn tester_composed_ru_card_surfaces_from_shipped_json() {
        let raw = include_str!("../locales/ru.json");
        let acc = shipped_card_triple(raw, "card_acc_one", "card_acc_few", "card_acc_many");
        let gen_forms = shipped_card_triple(raw, "card_gen_one", "card_gen_few", "card_gen_many");
        let found = locale_leaf(raw, &["words", "anki_import", "found_cards"]);
        let imported = locale_leaf(raw, &["words", "anki_import", "imported_cards"]);
        let success = locale_leaf(raw, &["sets", "import_success"]);
        let single_cases = [
            (0, "0 карточек"),
            (1, "1 карточку"),
            (2, "2 карточки"),
            (5, "5 карточек"),
            (11, "11 карточек"),
            (12, "12 карточек"),
            (21, "21 карточку"),
            (111, "111 карточек"),
            (112, "112 карточек"),
            (122, "122 карточки"),
        ];
        for (count, cards) in single_cases {
            let phrase = counted_from(Locale::ru, count, &acc);
            assert_eq!(phrase, cards, "acc count={count}");
            assert_eq!(
                found.replace("{cards}", &phrase),
                format!("Найдено {cards}"),
                "found count={count}"
            );
            assert_eq!(
                imported.replace("{cards}", &phrase),
                format!("Импортировано {cards}"),
                "imported count={count}"
            );
            assert_eq!(
                success.replace("{cards}", &phrase),
                format!("Успешно создано {cards}"),
                "import_success count={count}"
            );
        }
        let you_know = locale_leaf(raw, &["onboarding", "scoring", "you_know_count"]);
        let you_know_cases = [
            (1, 21, "Вы знаете 1 карточку из 21 карточки"),
            (2, 5, "Вы знаете 2 карточки из 5 карточек"),
            (5, 11, "Вы знаете 5 карточек из 11 карточек"),
            (11, 21, "Вы знаете 11 карточек из 21 карточки"),
            (21, 21, "Вы знаете 21 карточку из 21 карточки"),
            (0, 0, "Вы знаете 0 карточек из 0 карточек"),
            (1, 1, "Вы знаете 1 карточку из 1 карточки"),
        ];
        for (known, total, expected) in you_know_cases {
            let rendered = you_know
                .replace("{known_cards}", &counted_from(Locale::ru, known, &acc))
                .replace(
                    "{total_cards}",
                    &counted_from(Locale::ru, total, &gen_forms),
                );
            assert_eq!(rendered, expected, "you_know {known}/{total}");
        }
        let partial = locale_leaf(raw, &["sets", "import_partial"]);
        for (created, expected) in [
            (1, "Создано 1 карточку, пропущено 1 (уже есть)"),
            (2, "Создано 2 карточки, пропущено 1 (уже есть)"),
            (5, "Создано 5 карточек, пропущено 1 (уже есть)"),
            (21, "Создано 21 карточку, пропущено 1 (уже есть)"),
        ] {
            let rendered = partial
                .replace("{cards}", &counted_from(Locale::ru, created, &acc))
                .replace("{skipped}", "1");
            assert_eq!(rendered, expected, "import_partial created={created}");
        }
        let with_errors = locale_leaf(raw, &["sets", "import_with_errors"]);
        for (created, skipped, errors, expected) in [
            (21, 2, 5, "Создано 21 карточку, пропущено 2, ошибок: 5"),
            (1, 1, 1, "Создано 1 карточку, пропущено 1, ошибок: 1"),
        ] {
            let rendered = with_errors
                .replace("{cards}", &counted_from(Locale::ru, created, &acc))
                .replace("{skipped}", &skipped.to_string())
                .replace("{errors}", &errors.to_string());
            assert_eq!(rendered, expected, "import_with_errors created={created}");
        }
    }

    #[test]
    fn tester_composed_en_card_surfaces_from_shipped_json() {
        let raw = include_str!("../locales/en.json");
        let acc = shipped_card_triple(raw, "card_acc_one", "card_acc_few", "card_acc_many");
        let gen_forms = shipped_card_triple(raw, "card_gen_one", "card_gen_few", "card_gen_many");
        let you_know = locale_leaf(raw, &["onboarding", "scoring", "you_know_count"]);
        let rendered = you_know
            .replace("{known_cards}", &counted_from(Locale::en, 1, &acc))
            .replace("{total_cards}", &counted_from(Locale::en, 21, &gen_forms));
        assert_eq!(rendered, "You know 1 card of 21 cards");
        let found = locale_leaf(raw, &["words", "anki_import", "found_cards"]);
        for (count, expected) in [
            (0, "Found 0 cards"),
            (1, "Found 1 card"),
            (21, "Found 21 cards"),
        ] {
            assert_eq!(
                found.replace("{cards}", &counted_from(Locale::en, count, &acc)),
                expected,
                "found count={count}"
            );
        }
        let partial = locale_leaf(raw, &["sets", "import_partial"]);
        let rendered = partial
            .replace("{cards}", &counted_from(Locale::en, 1, &acc))
            .replace("{skipped}", "1");
        assert_eq!(rendered, "Created 1 card, skipped 1 (already present)");
    }

    #[test]
    fn tester_shipped_ko_vi_card_templates_and_composed_vectors() {
        let ko = include_str!("../locales/ko.json");
        for (stem, expected) in [
            ("card_acc_one", "카드 {count}개"),
            ("card_acc_few", "카드 {count}개"),
            ("card_acc_many", "카드 {count}개"),
            ("card_gen_one", "카드 {count}개"),
            ("card_gen_few", "카드 {count}개"),
            ("card_gen_many", "카드 {count}개"),
        ] {
            assert_eq!(
                locale_leaf(ko, &["common", "counters", stem]),
                expected,
                "ko {stem}"
            );
        }
        for (path, expected) in [
            (
                &["onboarding", "scoring", "you_know_count"][..],
                "{total_cards} 중 {known_cards}를 알고 있습니다",
            ),
            (&["words", "anki_import", "found_cards"][..], "{cards} 발견"),
            (
                &["words", "anki_import", "imported_cards"][..],
                "{cards}를 가져왔습니다",
            ),
            (
                &["sets", "import_success"][..],
                "{cards}가 성공적으로 생성되었습니다",
            ),
            (
                &["sets", "import_partial"][..],
                "{cards} 생성, {skipped}개 건너뜀 (이미 있음)",
            ),
            (
                &["sets", "import_with_errors"][..],
                "{cards} 생성, {skipped}개 건너뜀, 오류: {errors}",
            ),
        ] {
            let actual = locale_leaf(ko, path);
            assert_eq!(actual, expected, "ko {}", path.join("."));
            assert!(!actual.contains("{}"), "ko {} positional", path.join("."));
        }
        let ko_acc = shipped_card_triple(ko, "card_acc_one", "card_acc_few", "card_acc_many");
        let ko_gen = shipped_card_triple(ko, "card_gen_one", "card_gen_few", "card_gen_many");
        let ko_you_know = locale_leaf(ko, &["onboarding", "scoring", "you_know_count"]);
        assert_eq!(
            ko_you_know
                .replace("{known_cards}", &counted_from(Locale::ko, 1, &ko_acc))
                .replace("{total_cards}", &counted_from(Locale::ko, 21, &ko_gen)),
            "카드 21개 중 카드 1개를 알고 있습니다"
        );

        let vi = include_str!("../locales/vi.json");
        for (stem, expected) in [
            ("card_acc_one", "{count} thẻ"),
            ("card_acc_few", "{count} thẻ"),
            ("card_acc_many", "{count} thẻ"),
            ("card_gen_one", "{count} thẻ"),
            ("card_gen_few", "{count} thẻ"),
            ("card_gen_many", "{count} thẻ"),
        ] {
            assert_eq!(
                locale_leaf(vi, &["common", "counters", stem]),
                expected,
                "vi {stem}"
            );
        }
        for (path, expected) in [
            (
                &["onboarding", "scoring", "you_know_count"][..],
                "Bạn biết {known_cards} trong {total_cards}",
            ),
            (
                &["words", "anki_import", "found_cards"][..],
                "Tìm thấy {cards}",
            ),
            (
                &["words", "anki_import", "imported_cards"][..],
                "Đã nhập {cards}",
            ),
            (&["sets", "import_success"][..], "Đã tạo thành công {cards}"),
            (
                &["sets", "import_partial"][..],
                "Đã tạo {cards}, bỏ qua {skipped} (đã tồn tại)",
            ),
            (
                &["sets", "import_with_errors"][..],
                "Đã tạo {cards}, bỏ qua {skipped}, lỗi: {errors}",
            ),
        ] {
            let actual = locale_leaf(vi, path);
            assert_eq!(actual, expected, "vi {}", path.join("."));
            assert!(!actual.contains("{}"), "vi {} positional", path.join("."));
        }
        let vi_acc = shipped_card_triple(vi, "card_acc_one", "card_acc_few", "card_acc_many");
        let vi_partial = locale_leaf(vi, &["sets", "import_partial"]);
        assert_eq!(
            vi_partial
                .replace("{cards}", &counted_from(Locale::vi, 21, &vi_acc))
                .replace("{skipped}", "2"),
            "Đã tạo 21 thẻ, bỏ qua 2 (đã tồn tại)"
        );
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
